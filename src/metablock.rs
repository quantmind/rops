use crate::{
    blocks::{Metablock, check},
    error::{RopsError, RopsResult},
    settings::Settings,
};
use clap::builder::NonEmptyStringValueParser;
use minijinja::{Environment, UndefinedBehavior, context};
use reqwest::{
    Method,
    blocking::multipart::{Form, Part},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

/// Environment variable of an application holding the hash of its secrets
/// file, the same the python client uses
const SECRETS_HASH: &str = "METABLOCK_SECRETS_HASH";

/// Fields chosen when an application is created, the API ignores them in an
/// update
const CREATE_ONLY: [&str; 2] = ["kind", "internet_access"];

#[derive(clap::Subcommand, Debug, Clone)]
pub enum MetablockCommand {
    /// Deploy a tag of an application to a server, from its yaml manifest
    ///
    /// The application is named after the manifest file and is created when
    /// the server does not have it yet
    Deploy {
        /// Path of the yaml manifest, a template given server, app and tag
        path: PathBuf,
        /// Server id or name
        #[arg(long, env = "METABLOCK_SERVER", value_parser = NonEmptyStringValueParser::new())]
        server: String,
        /// Image tag to deploy
        #[arg(long, env = "METABLOCK_TAG", value_parser = NonEmptyStringValueParser::new())]
        tag: String,
        /// Deployment name
        #[arg(long, env = "METABLOCK_NAME", default_value = "shipped from rops")]
        name: String,
        /// File with the secrets of the application, encrypted with sops
        #[arg(long)]
        secrets: Option<PathBuf>,
        /// Show the manifest without deploying it
        #[arg(long)]
        dry_run: bool,
    },
    /// Ship a directory as a new deployment of an html block
    Ship {
        /// Path of the directory with the html bundle
        path: PathBuf,
        /// Id of the html block
        #[arg(long, env = "METABLOCK_BLOCK_ID", value_parser = NonEmptyStringValueParser::new())]
        block_id: String,
        /// Environment to ship to
        #[arg(long, env = "METABLOCK_ENV", default_value = "prod", value_parser = ["prod", "stage"])]
        env: String,
        /// Deployment name
        #[arg(long, env = "METABLOCK_NAME", default_value = "shipped from rops")]
        name: String,
        /// Timeout of the upload in seconds
        #[arg(long, env = "METABLOCK_API_TIMEOUT", default_value_t = 60)]
        timeout: u64,
        /// List the files of the bundle without shipping it
        #[arg(long)]
        dry_run: bool,
    },
}

/// An application running on a server
///
/// The fields are kept as the API returns them, to compare them with the ones
/// of the manifest.
#[derive(Debug, Clone, Deserialize)]
struct App {
    id: String,
    name: String,
    #[serde(default)]
    tag: Option<String>,
    #[serde(flatten)]
    fields: Map<String, Value>,
}

#[derive(Debug, Deserialize)]
struct AppDeployment {
    revision: u64,
}

#[derive(Debug, Deserialize)]
struct HtmlBlock {
    id: String,
    name: String,
}

/// The manifest of an application, rendered for a server and a tag
struct Manifest {
    app: String,
    text: String,
    config: Map<String, Value>,
}

/// The secrets file of an application, decrypted only when it is needed
struct SecretsFile {
    path: PathBuf,
    hash: String,
}

impl MetablockCommand {
    pub fn run(&self, settings: &Settings) -> RopsResult<()> {
        match self {
            Self::Deploy {
                path,
                server,
                tag,
                name,
                secrets,
                dry_run,
            } => {
                let mut manifest = Manifest::load(path, server, tag)?;
                let secrets = secrets.as_deref().map(SecretsFile::load).transpose()?;
                if let Some(secrets) = &secrets {
                    manifest.set_secrets_hash(&secrets.hash)?;
                }
                if *dry_run {
                    println!("{}", manifest.text);
                    return Ok(());
                }
                settings.blocks.metablock()?.deploy_app(
                    server,
                    tag,
                    name,
                    &manifest,
                    secrets.as_ref(),
                )
            }
            Self::Ship {
                path,
                block_id,
                env,
                name,
                timeout,
                dry_run,
            } => {
                let files = bundle_files(path)?;
                let bundle = zip_bundle(path, &files)?;
                log::info!(
                    "Bundle of '{}' has {} files, {} bytes compressed",
                    path.display(),
                    files.len(),
                    bundle.len()
                );
                if *dry_run {
                    for file in &files {
                        println!("{file}");
                    }
                    log::info!(
                        "Dry run mode enabled, nothing is shipped to block {block_id} {env}"
                    );
                    return Ok(());
                }
                settings.blocks.metablock()?.ship(
                    block_id,
                    env,
                    name,
                    bundle,
                    Duration::from_secs(*timeout),
                )
            }
        }
    }
}

impl Manifest {
    fn load(path: &Path, server: &str, tag: &str) -> RopsResult<Self> {
        let source = fs::read_to_string(path).map_err(|err| cannot_read(path, err))?;
        let file_name = path.file_name().unwrap_or_default().to_string_lossy();
        let app = file_name.split('.').next().unwrap_or_default();
        Self::render(&source, app, server, tag)
    }

    fn render(source: &str, app: &str, server: &str, tag: &str) -> RopsResult<Self> {
        let mut env = Environment::new();
        // a variable which does not exist is a typo, not an empty value
        env.set_undefined_behavior(UndefinedBehavior::Strict);
        let text = env
            .render_str(source, context! { server, app, tag })
            .map_err(|err| RopsError::Error(format!("Invalid manifest of app '{app}': {err}")))?;
        let config: Map<String, Value> =
            serde_yaml::from_str::<Option<_>>(&text)?.unwrap_or_default();
        for field in ["name", "tag"] {
            if config.contains_key(field) {
                return Err(RopsError::Error(format!(
                    "The manifest of app '{app}' cannot set '{field}': the name is \
                     the one of the file and the tag is given to the command"
                )));
            }
        }
        Ok(Self {
            app: app.to_string(),
            text,
            config,
        })
    }

    /// Keep the hash of the secrets file in the environment of the application
    ///
    /// The API never returns the value of a secret, so this is how the next
    /// deploy tells whether the file changed.
    fn set_secrets_hash(&mut self, hash: &str) -> RopsResult<()> {
        if self.config.contains_key("secrets") {
            return Err(RopsError::Error(
                "Secrets are in the manifest and in the secrets file".into(),
            ));
        }
        let env = self.config.entry("env").or_insert(Value::Null);
        if env.is_null() {
            *env = json!({});
        }
        env.as_object_mut()
            .ok_or_else(|| RopsError::Error("The env of the manifest is not a mapping".into()))?
            .insert(SECRETS_HASH.into(), hash.into());
        Ok(())
    }

    /// The fields of the manifest which differ from the running application
    ///
    /// An update is a new revision of the application even when nothing
    /// changed, so only these are sent.
    fn changes(&self, app: &App) -> RopsResult<Map<String, Value>> {
        let mut changes = Map::new();
        for (field, value) in &self.config {
            if same(app.field(field), value) {
                continue;
            }
            if CREATE_ONLY.contains(&field.as_str()) {
                return Err(RopsError::Error(format!(
                    "'{field}' of app '{}' is fixed when the app is created, it is {} \
                     and the manifest has {value}",
                    app.name,
                    app.field(field)
                )));
            }
            changes.insert(field.clone(), value.clone());
        }
        Ok(changes)
    }
}

impl App {
    fn field(&self, name: &str) -> &Value {
        self.fields.get(name).unwrap_or(&Value::Null)
    }

    /// The change of secrets to send: the ones of the file, and a null for each
    /// secret of the application the file no longer has, which removes it
    fn secret_changes(&self, secrets: BTreeMap<String, String>) -> Value {
        let mut changes: Map<String, Value> = self
            .field("secrets")
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|name| (name.to_string(), Value::Null))
            .collect();
        changes.extend(secrets.into_iter().map(|(k, v)| (k, v.into())));
        changes.into()
    }
}

impl SecretsFile {
    fn load(path: &Path) -> RopsResult<Self> {
        let content = fs::read(path).map_err(|err| cannot_read(path, err))?;
        let hash = Sha256::digest(&content)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        Ok(Self {
            path: path.to_path_buf(),
            hash,
        })
    }

    /// Decrypt the file with the sops command, the values are never logged
    fn decrypt(&self) -> RopsResult<BTreeMap<String, String>> {
        let output = Command::new("sops")
            .args(["-d", "--output-type", "json"])
            .arg(&self.path)
            .output()
            .map_err(|err| {
                RopsError::Error(format!(
                    "sops is required to read the secrets file, it failed to run: {err}"
                ))
            })?;
        if !output.status.success() {
            return Err(RopsError::Error(format!(
                "sops failed to decrypt '{}': {}",
                self.path.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        parse_secrets(&output.stdout)
    }
}

/// The secrets of a decrypted file, under its `secrets` key
///
/// The key is required: without it every secret of the application would be
/// removed because of a typo. An empty mapping removes them all on purpose.
/// The errors leave out the content of the file, which is secret.
fn parse_secrets(content: &[u8]) -> RopsResult<BTreeMap<String, String>> {
    let data: Value = serde_json::from_slice(content)
        .map_err(|_| RopsError::Error("The decrypted secrets file is not valid JSON".into()))?;
    let secrets = data
        .get("secrets")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            RopsError::Error(
                "The secrets file needs a 'secrets' key with the secrets by name, \
                 use 'secrets: {}' to remove them all"
                    .into(),
            )
        })?;
    Ok(secrets
        .iter()
        .map(|(name, value)| match value {
            Value::String(value) => (name.clone(), value.clone()),
            value => (name.clone(), value.to_string()),
        })
        .collect())
}

/// Whether two values are the same, with numbers compared by value
///
/// A manifest has `cpu: 1` where the API returns `1.0`.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a == b || a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

fn cannot_read(path: &Path, err: std::io::Error) -> RopsError {
    RopsError::Error(format!("Cannot read '{}': {err}", path.display()))
}

/// The files of a bundle, as sorted paths relative to its directory
fn bundle_files(root: &Path) -> RopsResult<Vec<String>> {
    if !root.is_dir() {
        return Err(RopsError::Error(format!(
            "'{}' is not a directory",
            root.display()
        )));
    }
    let mut files = Vec::new();
    collect_files(root, "", &mut files)?;
    if files.is_empty() {
        return Err(RopsError::Error(format!(
            "'{}' has no files to ship",
            root.display()
        )));
    }
    files.sort();
    Ok(files)
}

fn collect_files(dir: &Path, prefix: &str, files: &mut Vec<String>) -> RopsResult<()> {
    for entry in fs::read_dir(dir).map_err(|err| cannot_read(dir, err))? {
        let entry = entry?;
        let path = entry.path();
        let file_name = entry.file_name();
        let file_name = file_name.to_str().ok_or_else(|| {
            RopsError::Error(format!("The name of '{}' is not UTF-8", path.display()))
        })?;
        let name = format!("{prefix}{file_name}");
        if !path.is_dir() {
            files.push(name);
        } else if entry.file_type()?.is_symlink() {
            // it could point to a parent and never end
            log::warn!("Skipping '{name}', a link to a directory");
        } else {
            collect_files(&path, &format!("{name}/"), files)?;
        }
    }
    Ok(())
}

fn zip_bundle(root: &Path, files: &[String]) -> RopsResult<Vec<u8>> {
    let zip_error = |err| RopsError::Error(format!("Failed to zip the bundle: {err}"));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for file in files {
        let path = root.join(file);
        let content = fs::read(&path).map_err(|err| cannot_read(&path, err))?;
        zip.start_file(file.as_str(), options).map_err(zip_error)?;
        zip.write_all(&content)?;
    }
    Ok(zip.finish().map_err(zip_error)?.into_inner())
}

impl Metablock {
    fn deploy_app(
        &self,
        server: &str,
        tag: &str,
        name: &str,
        manifest: &Manifest,
        secrets: Option<&SecretsFile>,
    ) -> RopsResult<()> {
        let apps_url = format!("{}/v1/servers/{server}/apps", self.api_url);
        log::info!("Fetching the apps of server '{server}' from {apps_url}");
        let apps: Vec<App> = check(self.request(Method::GET, apps_url.clone()).send()?)?.json()?;
        let Some(mut app) = apps.into_iter().find(|app| app.name == manifest.app) else {
            let mut body = manifest.config.clone();
            body.insert("name".into(), manifest.app.as_str().into());
            body.insert("tag".into(), tag.into());
            if let Some(secrets) = secrets {
                body.insert("secrets".into(), json!(secrets.decrypt()?));
            }
            let request = self.request(Method::POST, apps_url).json(&body);
            let app: App = check(request.send()?)?.json()?;
            log::info!(
                "Created app '{}' on server '{server}' with tag {tag}",
                app.name
            );
            return Ok(());
        };
        let app_url = format!("{}/v1/apps/{}", self.api_url, app.id);
        let mut changes = manifest.changes(&app)?;
        if let Some(secrets) = secrets
            && app.field("env")[SECRETS_HASH] != secrets.hash.as_str()
        {
            changes.insert("secrets".into(), app.secret_changes(secrets.decrypt()?));
        }
        if !changes.is_empty() {
            let request = self.request(Method::PATCH, app_url.clone()).json(&changes);
            app = check(request.send()?)?.json()?;
            // the names only, the values may be secret
            let fields: Vec<_> = changes.keys().map(String::as_str).collect();
            log::info!("Updated app '{}': {}", app.name, fields.join(", "));
        }
        if app.tag.as_deref() != Some(tag) {
            let request = self
                .request(Method::POST, format!("{app_url}/deployments"))
                .json(&json!({ "tag": tag, "name": name }));
            let deployment: AppDeployment = check(request.send()?)?.json()?;
            log::info!(
                "Deployed tag {tag} to app '{}', revision {}",
                app.name,
                deployment.revision
            );
        } else if changes.is_empty() {
            log::info!("App '{}' already runs tag {tag}", app.name);
        }
        Ok(())
    }

    fn ship(
        &self,
        block_id: &str,
        env: &str,
        name: &str,
        bundle: Vec<u8>,
        timeout: Duration,
    ) -> RopsResult<()> {
        let block_url = format!("{}/v1/blocks/{block_id}", self.api_url);
        log::info!("Fetching block information from {block_url}");
        let block: HtmlBlock = check(self.request(Method::GET, block_url).send()?)?.json()?;
        // the API takes the format of the bundle from its content type
        let part = Part::bytes(bundle)
            .file_name("bundle.zip")
            .mime_str("application/zip")?;
        let form = Form::new()
            .text("name", name.to_string())
            .text("env", env.to_string())
            .part("bundle", part);
        let url = format!("{}/v1/blocks/{}/deployments", self.api_url, block.id);
        check(
            self.request(Method::POST, url)
                .timeout(timeout)
                .multipart(form)
                .send()?,
        )?;
        log::info!("Shipped the bundle to block '{}' {env}", block.name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(fields: Value) -> App {
        let mut data = json!({"id": "1", "name": "web", "tag": "1.0"});
        data.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        serde_json::from_value(data).unwrap()
    }

    fn manifest(source: &str) -> Manifest {
        Manifest::render(source, "web", "main", "1.0").unwrap()
    }

    #[test]
    fn manifest_is_a_template() {
        let m = manifest("image: nginx\nenv:\n  A: {{ app }}-{{ server }}\n  TAG: \"{{ tag }}\"");
        assert_eq!(m.config["env"], json!({"A": "web-main", "TAG": "1.0"}));
        assert!(Manifest::render("image: {{ nope }}", "web", "main", "1.0").is_err());
    }

    #[test]
    fn manifest_is_named_after_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("web.prod.yaml");
        fs::write(&path, "").unwrap();
        let m = Manifest::load(&path, "main", "1.0").unwrap();
        assert_eq!(m.app, "web");
        assert!(m.config.is_empty());
    }

    #[test]
    fn manifest_cannot_set_name_or_tag() {
        assert!(Manifest::render("name: api", "web", "main", "1.0").is_err());
        assert!(Manifest::render("tag: '2'", "web", "main", "1.0").is_err());
    }

    #[test]
    fn only_differences_are_changes() {
        let running = app(json!({"image": "nginx", "cpu": 1.0, "memory": 128, "port": 80}));
        let m = manifest("image: nginx\ncpu: 1\nmemory: 256");
        let changes = m.changes(&running).unwrap();
        assert_eq!(Value::Object(changes), json!({"memory": 256}));
    }

    #[test]
    fn create_only_fields_cannot_change() {
        let running = app(json!({"internet_access": true}));
        assert!(manifest("internet_access: true").changes(&running).is_ok());
        assert!(
            manifest("internet_access: false")
                .changes(&running)
                .is_err()
        );
    }

    #[test]
    fn secrets_hash_goes_in_the_env() {
        let mut m = manifest("env:\n  A: b");
        m.set_secrets_hash("abc").unwrap();
        assert_eq!(m.config["env"], json!({"A": "b", SECRETS_HASH: "abc"}));
        let mut m = manifest("image: nginx");
        m.set_secrets_hash("abc").unwrap();
        assert_eq!(m.config["env"], json!({SECRETS_HASH: "abc"}));
        assert!(
            manifest("secrets:\n  A: b")
                .set_secrets_hash("abc")
                .is_err()
        );
    }

    #[test]
    fn secrets_file_hash_is_sha256() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.yaml");
        fs::write(&path, "abc").unwrap();
        assert_eq!(
            SecretsFile::load(&path).unwrap().hash,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn missing_secrets_are_removed() {
        let secrets = parse_secrets(br#"{"secrets": {"A": "x", "N": 5}}"#).unwrap();
        let running = app(json!({"secrets": ["A", "OLD"]}));
        assert_eq!(
            running.secret_changes(secrets),
            json!({"A": "x", "N": "5", "OLD": null})
        );
    }

    #[test]
    fn secrets_key_is_required() {
        assert!(parse_secrets(br#"{"secrets": {}}"#).unwrap().is_empty());
        for content in [r#"{"secret": {"A": "x"}}"#, r#"{"secrets": null}"#] {
            assert!(parse_secrets(content.as_bytes()).is_err());
        }
        let err = parse_secrets(br#"{"secrets": "hunter2"}"#).unwrap_err();
        assert!(!err.to_string().contains("hunter2"));
    }

    #[test]
    fn bundle_has_the_files_of_the_directory() {
        let dir = tempfile::tempdir().unwrap();
        assert!(bundle_files(dir.path()).is_err());
        fs::create_dir(dir.path().join("assets")).unwrap();
        fs::write(dir.path().join("index.html"), "<html>").unwrap();
        fs::write(dir.path().join("assets/app.js"), "js").unwrap();
        let files = bundle_files(dir.path()).unwrap();
        assert_eq!(files, ["assets/app.js", "index.html"]);
        let bundle = zip_bundle(dir.path(), &files).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(bundle)).unwrap();
        assert_eq!(zip.len(), 2);
        let html = std::io::read_to_string(zip.by_name("index.html").unwrap()).unwrap();
        assert_eq!(html, "<html>");
        assert!(bundle_files(&dir.path().join("index.html")).is_err());
    }
}
