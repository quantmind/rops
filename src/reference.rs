//! The command reference of the documentation site, generated from the clap
//! definitions, with a page for each command
//!
//! It is only built for the tests: one fails when a page is out of date, and
//! `make docs-reference` writes them.

use crate::CliArgs;
use clap::{Arg, Command, CommandFactory};
use std::{collections::BTreeMap, fs, path::Path};

/// Every file in this directory is generated
const PAGES: &str = "site/src/content/docs/commands";

/// What links to a site: the help has the address after the text, to read it in
/// a terminal, and the pages have the text as the link
const LINKS: [(&str, &str); 3] = [
    ("Metablock", "https://metablock.io"),
    ("REST API", "https://api.metablock.io/v1/docs"),
    ("documentation", "https://docs.metablock.io"),
];

/// The page with its links, the first mention of Metablock is always one
fn with_links(page: &str) -> String {
    let start = page.find("\n---\n").unwrap_or_default();
    let (header, body) = page.split_at(start);
    let mut body = body.to_string();
    for (text, url) in LINKS {
        body = body.replace(&format!("{text} ({url})"), &format!("[{text}]({url})"));
    }
    let (text, url) = LINKS[0];
    if let Some(at) = body.find(text)
        && !body[..at].ends_with('[')
    {
        body.replace_range(at..at + text.len(), &format!("[{text}]({url})"));
    }
    format!("{header}{body}")
}

/// The pages by file name
fn reference() -> BTreeMap<String, String> {
    let mut command = CliArgs::command();
    command.build();
    let mut index = header("Commands", "Every rops command", 0);
    index.push_str(
        "\nEach page explains a command, what it is for and every option it takes. The same \
         information is in the terminal, with `--help` after any command.\n\n\
         | Command | Description |\n| --- | --- |\n",
    );
    let mut pages = BTreeMap::new();
    for (order, sub) in visible(&command).enumerate() {
        let name = sub.get_name();
        let about = about(sub);
        index.push_str(&format!(
            "| [`rops {name}`](/commands/{name}/) | {about} |\n"
        ));
        let mut page = header(&format!("rops {name}"), &about, order + 1);
        write_command(&mut page, sub, "rops", 1);
        pages.insert(format!("{name}.md"), page);
    }
    pages.insert("index.md".into(), index);
    pages
        .into_iter()
        .map(|(name, page)| (name, with_links(&page)))
        .collect()
}

/// The front matter of a page, its strings are quoted as JSON, which is YAML
fn header(title: &str, description: &str, order: usize) -> String {
    let label = if order == 0 { "Overview" } else { title };
    format!(
        "---\n\
         # generated from the command definitions by `make docs-reference`, do not edit\n\
         title: {title:?}\n\
         description: {description:?}\n\
         editUrl: false\n\
         sidebar:\n  label: {label:?}\n  order: {order}\n\
         ---\n"
    )
}

fn about(command: &Command) -> String {
    command
        .get_about()
        .map(|about| about.to_string())
        .unwrap_or_default()
}

fn visible(command: &Command) -> impl Iterator<Item = &Command> {
    command
        .get_subcommands()
        .filter(|sub| !sub.is_hide_set() && sub.get_name() != "help")
}

fn write_command(page: &mut String, command: &Command, parent: &str, level: usize) {
    let path = format!("{parent} {}", command.get_name());
    // the title of the page is the heading of its command
    if level > 1 {
        page.push_str(&format!("\n{} `{path}`\n", "#".repeat(level)));
    }
    if let Some(about) = command.get_long_about().or_else(|| command.get_about()) {
        page.push_str(&format!("\n{}\n", about.to_string().trim()));
    }
    let aliases: Vec<_> = command
        .get_all_aliases()
        .map(|alias| format!("`{alias}`"))
        .collect();
    if !aliases.is_empty() {
        page.push_str(&format!("\nAlias: {}\n", aliases.join(", ")));
    }
    if command.has_subcommands() {
        for sub in visible(command) {
            write_command(page, sub, &path, level + 1);
        }
        return;
    }
    let args: Vec<_> = command
        .get_arguments()
        .filter(|arg| !arg.is_hide_set() && arg.get_id() != "help")
        .collect();
    let mut usage = path;
    if args.iter().any(|arg| !arg.is_positional()) {
        usage.push_str(" [OPTIONS]");
    }
    for arg in args.iter().filter(|arg| arg.is_required_set()) {
        usage.push(' ');
        usage.push_str(&signature(arg, false));
    }
    page.push_str(&format!("\n```bash\n{usage}\n```\n"));
    if !args.is_empty() {
        page.push_str("\n| Argument | Description |\n| --- | --- |\n");
    }
    for arg in args {
        page.push_str(&format!(
            "| `{}` | {} |\n",
            signature(arg, true),
            description(arg)
        ));
    }
}

/// The argument as it is typed, such as `<NAME>` or `-e, --env <ENV>`
fn signature(arg: &Arg, short: bool) -> String {
    let value = arg
        .get_value_names()
        .and_then(|names| names.first())
        .map(|name| format!("<{name}>"))
        .unwrap_or_default();
    let Some(long) = arg.get_long() else {
        return value;
    };
    let mut text = match arg.get_short() {
        Some(letter) if short => format!("-{letter}, --{long}"),
        _ => format!("--{long}"),
    };
    if arg.get_action().takes_values() {
        text.push(' ');
        text.push_str(&value);
    }
    text
}

fn description(arg: &Arg) -> String {
    let help = arg.get_long_help().or_else(|| arg.get_help());
    let mut parts = vec![
        help.map(|help| help.to_string().replace('\n', " ").replace('|', "\\|"))
            .unwrap_or_default(),
    ];
    if arg.get_action().takes_values() {
        let values: Vec<_> = arg
            .get_possible_values()
            .iter()
            .map(|value| format!("`{}`", value.get_name()))
            .collect();
        if !values.is_empty() {
            parts.push(format!("One of {}", values.join(", ")));
        }
        let defaults: Vec<_> = arg
            .get_default_values()
            .iter()
            .map(|value| format!("`{}`", value.to_string_lossy()))
            .collect();
        if !defaults.is_empty() {
            parts.push(format!("Default: {}", defaults.join(", ")));
        }
    }
    // the name only, the value is the one of the machine writing the page
    if let Some(env) = arg.get_env() {
        parts.push(format!("Variable: `{}`", env.to_string_lossy()));
    }
    parts.retain(|part| !part.is_empty());
    parts.join(". ")
}

#[test]
fn command_reference_is_up_to_date() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(PAGES);
    let pages = reference();
    if std::env::var_os("UPDATE_REFERENCE").is_some() {
        fs::create_dir_all(&dir).unwrap();
        for name in written(&dir)
            .keys()
            .filter(|name| !pages.contains_key(*name))
        {
            fs::remove_file(dir.join(name)).unwrap();
        }
        for (name, page) in &pages {
            fs::write(dir.join(name), page).unwrap();
        }
    }
    assert!(
        written(&dir) == pages,
        "{PAGES} is out of date, run `make docs-reference`"
    );
}

fn written(dir: &Path) -> BTreeMap<String, String> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            (name, fs::read_to_string(entry.path()).unwrap())
        })
        .collect()
}

#[test]
fn addresses_are_links() {
    for (name, page) in reference() {
        for (at, _) in page.match_indices("https://") {
            assert!(page[..at].ends_with("]("), "{name} has a bare address");
        }
    }
}
