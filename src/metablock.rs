use crate::{
    error::{RopsError, RopsResult},
    settings::Settings,
    utils::as_true,
};
use clap::builder::NonEmptyStringValueParser;
use minijinja::{Environment, UndefinedBehavior, context};
use reqwest::{
    Method,
    blocking::{
        Client, Response,
        multipart::{Form, Part},
    },
};
use serde::{Deserialize, Serialize};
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
    /// Create or update a block from its yaml manifest
    ///
    /// A block is one website or service served at an address of your domain.
    /// An html block, with `html: true`, serves the files of a website. Any
    /// other block forwards the requests of its routes to an upstream, a
    /// service you run.
    ///
    /// The block is named after the manifest file, unless the manifest has a
    /// name or a subdomain. It is created when the space does not have it, and
    /// updated when it does. In the manifest, `{{ space }}` and `{{ block }}`
    /// are replaced with the space and the name of the file.
    Block {
        /// Path of the yaml manifest, or of a directory of them, a template
        /// given space and block
        path: PathBuf,
        /// Space of the block, instead of the one of the manifest or settings
        #[arg(long, value_parser = NonEmptyStringValueParser::new())]
        space: Option<String>,
        /// Show the request without calling the API
        #[arg(long)]
        dry_run: bool,
    },
    /// Deploy a tag of an application to a server, from its yaml manifest
    ///
    /// The manifest says what the application needs: its image, cpu, memory,
    /// port and environment variables. The application is named after the file,
    /// so `web.yaml` is the application `web`. In the manifest, `{{ server }}`,
    /// `{{ app }}` and `{{ tag }}` are replaced with the server, the name of
    /// the application and the tag.
    ///
    /// The application is created when the server does not have it. Otherwise
    /// only the fields which changed are updated, and the tag is deployed when
    /// it is not the one running, so running it twice changes nothing.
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
    /// Deploy the files of a website to an html block
    ///
    /// It zips the directory with the built website and uploads it as a new
    /// deployment of the block. The html block has to exist already, create it
    /// with `rops metablock block`.
    ///
    /// Ship to `stage` to try a deployment, and to `prod` to make it live.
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

/// Create or update blocks, or log their requests in a dry run
///
/// Used by the block command and by the deploy of a chart with a block.
pub fn apply_blocks(settings: &Settings, blocks: &[BlockConfig], dry_run: bool) -> RopsResult<()> {
    if dry_run {
        // no client, a dry run needs no credentials
        return blocks.iter().try_for_each(|block| block.dry_run(settings));
    }
    let metablock = settings.blocks.metablock()?;
    blocks
        .iter()
        .try_for_each(|block| metablock.apply(settings, block))
}

/// The name of a manifest, the one of its file up to the first dot
fn manifest_name(path: &Path) -> String {
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    file_name.split('.').next().unwrap_or_default().to_string()
}

fn render_manifest(source: &str, name: &str, context: minijinja::Value) -> RopsResult<String> {
    let mut env = Environment::new();
    // a variable which does not exist is a typo, not an empty value
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.render_str(source, context)
        .map_err(|err| RopsError::Error(format!("Invalid manifest '{name}': {err}")))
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
            Self::Block {
                path,
                space,
                dry_run,
            } => {
                let default_space = space.as_ref().unwrap_or(&settings.blocks.default_space);
                let mut blocks = BlockConfig::load(path, default_space)?;
                if space.is_some() {
                    for block in &mut blocks {
                        block.space = space.clone();
                    }
                }
                apply_blocks(settings, &blocks, *dry_run)
            }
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
        Self::render(&source, &manifest_name(path), server, tag)
    }

    fn render(source: &str, app: &str, server: &str, tag: &str) -> RopsResult<Self> {
        let text = render_manifest(source, app, context! { server, app, tag })?;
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

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BlockSettings {
    #[serde(default = "Metablock::get_default_api_url")]
    pub api_url: String,
    #[serde(default = "Metablock::get_default_space")]
    pub default_space: String,
    /// Organization the metablock API calls act within, by name or by id
    ///
    /// It is the organization owning the spaces the blocks belong to, which is
    /// not necessarily named after them: the `quantmind` space is owned by the
    /// `metablock` organization.
    #[serde(default = "Metablock::get_default_org")]
    pub org: String,
}

#[derive(Debug, Default, Clone, Deserialize, Serialize)]
pub struct BlockConfig {
    /// Name of the block, it can be left out when the block has a subdomain
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Part of the block domain before the domain of the space, when it is
    /// not the name of the block: `app.v2` serves the block at
    /// `app.v2.<space domain>`, and its name is `app-v2`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subdomain: Option<String>,
    pub space: Option<String>,
    /// URL of the service receiving the requests of the routes without an
    /// upstream of their own
    ///
    /// The API stores the upstream on each route, so this is not sent: it is
    /// copied to the routes by [`BlockConfig::body`].
    #[serde(default, skip_serializing)]
    pub upstream: Option<String>,
    /// Left out of the request when not set, an html block needs none
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routes: Option<Vec<Route>>,
    /// Left out of the request when not set, the API refuses a null list
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub root: bool,
    #[serde(default)]
    pub html: bool,
    #[serde(default)]
    pub use_cdn: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acme: Option<bool>,
    /// Who can reach the block, checked by the API
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<String>,
    /// Fields which are not of a block, never sent
    #[serde(flatten, skip_serializing)]
    pub unknown: BTreeMap<String, Value>,
}

#[derive(Debug, Default, Clone, Deserialize, Serialize)]
pub struct Route {
    pub name: String,
    pub protocols: Vec<String>,
    pub paths: Vec<String>,
    /// HTTP methods of the route, every method when empty
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub methods: Vec<String>,
    #[serde(default)]
    pub plugins: Vec<Plugin>,
    #[serde(default = "as_true")]
    pub preserve_host: bool,
    #[serde(default)]
    pub strip_path: bool,
    /// Tags of the route in Kong, used by extensions to find it
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// URL of the service receiving the requests of the route, the upstream
    /// of the block when not set
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<String>,
}

#[derive(Debug, Default, Clone, Deserialize, Serialize)]
pub struct Plugin {
    pub name: String,
    pub config: Value, // flexible plugin configuration
}

#[derive(Debug, Default, Clone, Deserialize, Serialize)]
pub struct Org {
    pub id: String,
    pub short_name: String,
}

#[derive(Debug, Default, Clone, Deserialize, Serialize)]
pub struct Space {
    pub id: String,
    pub name: String,
    pub hosted: bool,
    pub domain: String,
}

#[derive(Debug, Default, Clone, Deserialize, Serialize)]
pub struct Block {
    pub id: String,
    pub name: String,
    pub space: Space,
    pub full_name: String,
}

/// How the requests to the metablock API are authenticated
#[derive(Debug, Clone)]
pub enum Credential {
    /// An API key, sent in the `x-metablock-api-key` header
    ApiKey(String),
    /// The session of an app user, sent in the `metablock-jwt` cookie
    Session(String),
}

/// The session the API gives back for an identity token
#[derive(Debug, Deserialize)]
struct Session {
    jwt: String,
}

/// The token GitHub Actions issues to a workflow
#[derive(Debug, Deserialize)]
struct GithubToken {
    value: String,
}

/// Audience of the identity tokens the metablock API accepts
const IDENTITY_AUDIENCE: &str = "api.metablock.io";

pub struct Metablock {
    pub api_url: String,
    pub credential: Credential,
    /// Id of the organization the requests act within
    pub org_id: String,
    pub client: Client,
}

impl BlockConfig {
    /// The blocks of a yaml manifest, or of every one in a directory
    fn load(path: &Path, space: &str) -> RopsResult<Vec<Self>> {
        let mut paths = Vec::new();
        if path.is_dir() {
            for entry in fs::read_dir(path).map_err(|err| cannot_read(path, err))? {
                let file = entry?.path();
                if file.is_file() && file.extension().is_some_and(|ext| ext == "yaml") {
                    paths.push(file);
                }
            }
            paths.sort();
        } else {
            paths.push(path.to_path_buf());
        }
        if paths.is_empty() {
            return Err(RopsError::Error(format!(
                "'{}' has no yaml manifests",
                path.display()
            )));
        }
        paths
            .iter()
            .map(|path| {
                let source = fs::read_to_string(path).map_err(|err| cannot_read(path, err))?;
                Self::render(&source, &manifest_name(path), space)
            })
            .collect()
    }

    /// The block of a manifest, named after its file unless it says otherwise
    fn render(source: &str, name: &str, space: &str) -> RopsResult<Self> {
        let text = render_manifest(source, name, context! { space, block => name })?;
        let mut block: Self = serde_yaml::from_str(&text)
            .map_err(|err| RopsError::Error(format!("Invalid manifest '{name}': {err}")))?;
        if !block.unknown.is_empty() {
            let fields: Vec<_> = block.unknown.keys().map(String::as_str).collect();
            return Err(RopsError::Error(format!(
                "Unknown fields in manifest '{name}': {}",
                fields.join(", ")
            )));
        }
        if block.name.is_none() && block.subdomain.is_none() {
            block.name = Some(name.to_string());
        }
        // fail on a bad manifest before any block is applied
        block.body()?;
        Ok(block)
    }

    /// The name of the block, given or taken from the subdomain
    ///
    /// The API names a block with a subdomain after it, the dot replaced by a
    /// dash, so `app.v2` is the block `app-v2`. The name is needed to find
    /// the block before deciding to create or update it.
    pub fn block_name(&self) -> RopsResult<String> {
        match (&self.name, &self.subdomain) {
            (Some(name), _) => Ok(name.clone()),
            (None, Some(subdomain)) => Ok(subdomain.replace('.', "-")),
            (None, None) => Err(RopsError::Error(
                "A block needs a name or a subdomain".into(),
            )),
        }
    }

    /// The space of the block, the default space of the settings when not set
    pub fn space_name(&self, settings: &Settings) -> String {
        self.space
            .clone()
            .unwrap_or_else(|| settings.blocks.default_space.clone())
    }

    /// The block sent to the API, every route with its upstream
    ///
    /// A route without an upstream of its own gets the upstream of the block,
    /// and the API refuses a route without one.
    pub fn body(&self) -> RopsResult<BlockConfig> {
        let mut body = self.clone();
        for route in body.routes.iter_mut().flatten() {
            if route.upstream.is_none() {
                route.upstream = Some(self.upstream.clone().ok_or_else(|| {
                    RopsError::Error(format!(
                        "Route '{}' has no upstream and the block has none",
                        route.name
                    ))
                })?);
            }
        }
        Ok(body)
    }

    /// Log the block a deploy would apply, without calling the API
    ///
    /// Used by a dry run, so it needs no API token. Whether the block would be
    /// created or updated is not known without asking the API.
    pub fn dry_run(&self, settings: &Settings) -> RopsResult<()> {
        let name = self.block_name()?;
        let space = self.space_name(settings);
        log::info!(
            "Dry run mode enabled, block '{name}' in space '{space}' is not applied, \
             its request body would be:\n{}",
            serde_json::to_string_pretty(&self.body()?)?
        );
        Ok(())
    }
}

impl Default for BlockSettings {
    fn default() -> Self {
        Self {
            api_url: Metablock::get_default_api_url(),
            default_space: Metablock::get_default_space(),
            org: Metablock::get_default_org(),
        }
    }
}

impl BlockSettings {
    /// The client of the metablock API, with its credential
    ///
    /// The API key in `METABLOCK_API_TOKEN` comes first. Without one, a GitHub
    /// Actions workflow allowed to request a token (`id-token: write`)
    /// exchanges the token GitHub issues to it for the session of the app
    /// user with that identity.
    pub fn metablock(&self) -> RopsResult<Metablock> {
        let client = Client::new();
        let credential = match std::env::var("METABLOCK_API_TOKEN") {
            Ok(api_token) => Credential::ApiKey(api_token),
            Err(_) => match github_token(&client)? {
                Some(token) => {
                    Credential::Session(exchange_identity_token(&client, &self.api_url, &token)?)
                }
                None => {
                    return Err(RopsError::Error(
                        "METABLOCK_API_TOKEN not set and not in a GitHub Actions workflow \
                         allowed to request a token - add it to your env or the .env file"
                            .into(),
                    ));
                }
            },
        };
        Metablock::new(&self.api_url, credential, client).with_org(&self.org)
    }
}

/// The token GitHub Actions issues to the workflow for the metablock API
///
/// None outside a workflow, or in a workflow without the `id-token: write`
/// permission, where the runner does not set the variables to request it.
fn github_token(client: &Client) -> RopsResult<Option<String>> {
    let (Ok(url), Ok(bearer)) = (
        std::env::var("ACTIONS_ID_TOKEN_REQUEST_URL"),
        std::env::var("ACTIONS_ID_TOKEN_REQUEST_TOKEN"),
    ) else {
        return Ok(None);
    };
    log::info!("Requesting a GitHub Actions token for {IDENTITY_AUDIENCE}");
    let response = client
        .get(url)
        .query(&[("audience", IDENTITY_AUDIENCE)])
        .bearer_auth(bearer)
        .send()?;
    let token: GithubToken = check(response)?.json()?;
    Ok(Some(token.value))
}

/// The session of the app user whose identity is the subject of the token
fn exchange_identity_token(client: &Client, api_url: &str, token: &str) -> RopsResult<String> {
    let url = format!("{api_url}/v1/identity/token");
    log::info!("Exchanging the identity token for a session at {url}");
    let response = client
        .post(url)
        .header("User-Agent", "quantmind/rops")
        .json(&serde_json::json!({ "token": token }))
        .send()?;
    let session: Session = check(response)?.json()?;
    Ok(session.jwt)
}

impl Metablock {
    pub fn get_default_api_url() -> String {
        std::env::var("METABLOCK_API_URL")
            .unwrap_or_else(|_| "https://api.metablock.io".to_string())
    }

    pub fn get_default_space() -> String {
        std::env::var("METABLOCK_SPACE").unwrap_or_else(|_| "metablock".to_string())
    }

    pub fn get_default_org() -> String {
        std::env::var("METABLOCK_ORG").unwrap_or_else(|_| "metablock".to_string())
    }

    fn new<S: Into<String>>(api_url: S, credential: Credential, client: Client) -> Self {
        Self {
            api_url: api_url.into(),
            credential,
            org_id: String::new(),
            client,
        }
    }

    /// Resolve the organization the requests act within
    ///
    /// The header only matches organizations by id, so an organization named
    /// in the configuration has to be looked up first.
    fn with_org(mut self, org: &str) -> RopsResult<Self> {
        let url = format!("{}/v1/orgs/{org}", self.api_url);
        log::info!("Fetching organization information from {url}");
        let org: Org = check(self.key_request(Method::GET, url).send()?)?.json()?;
        log::info!(
            "Acting within organization '{}' - {}",
            org.short_name,
            org.id
        );
        self.org_id = org.id;
        Ok(self)
    }

    /// A request authenticated with the credential only
    ///
    /// Used for the endpoints resolving the organization itself, which cannot
    /// require the organization header.
    fn key_request(&self, method: Method, url: String) -> reqwest::blocking::RequestBuilder {
        let request = self
            .client
            .request(method, url)
            .header("User-Agent", "quantmind/rops");
        match &self.credential {
            Credential::ApiKey(key) => request.header("x-metablock-api-key", key),
            Credential::Session(jwt) => request.header("Cookie", format!("metablock-jwt={jwt}")),
        }
    }

    /// A request acting within the resolved organization
    ///
    /// The API resolves the organization from this header and answers `422`
    /// when it is missing, so every block endpoint needs it.
    pub fn request(&self, method: Method, url: String) -> reqwest::blocking::RequestBuilder {
        self.key_request(method, url)
            .header("x-metablock-org-id", &self.org_id)
    }

    pub fn apply(&self, settings: &Settings, block_config: &BlockConfig) -> RopsResult<()> {
        let space_name = block_config.space_name(settings);
        let name = block_config.block_name()?;
        if let Some(block) = self.get_block(&space_name, &name)? {
            log::info!("Block '{name}' already exists in space '{space_name}'. Updating...");
            let block = self.update_block(&block.id, block_config)?;
            log::info!("Block '{}' updated", block.full_name);
        } else {
            log::info!("Creating new block '{name}' in space '{space_name}'");
            let block = self.create_block(&space_name, block_config)?;
            log::info!("Block '{}' created", block.full_name);
        }
        Ok(())
    }

    pub fn get_block(&self, space_name: &str, block_name: &str) -> RopsResult<Option<Block>> {
        let url = format!(
            "{}/v1/spaces/{space_name}/blocks?name={block_name}",
            self.api_url
        );
        log::info!("Fetching block information from {url}");
        let blocks: Vec<Block> = check(self.request(Method::GET, url).send()?)?.json()?;
        if blocks.is_empty() {
            Ok(None)
        } else {
            Ok(Some(blocks[0].clone()))
        }
    }

    pub fn create_block(&self, space_name: &str, block_config: &BlockConfig) -> RopsResult<Block> {
        let url = format!("{}/v1/spaces/{space_name}/blocks", self.api_url);
        let response = self
            .request(Method::POST, url)
            .json(&block_config.body()?)
            .send()?;
        Ok(check(response)?.json()?)
    }

    pub fn update_block(&self, block_id: &str, block_config: &BlockConfig) -> RopsResult<Block> {
        let url = format!("{}/v1/blocks/{block_id}", self.api_url);
        let response = self
            .request(Method::PATCH, url)
            .json(&block_config.body()?)
            .send()?;
        Ok(check(response)?.json()?)
    }
}

/// Report an error response by its status and body
///
/// Decoding an error response would fail with reqwest's opaque "error decoding
/// response body", losing both the status and the message from the API.
pub(crate) fn check(response: Response) -> RopsResult<Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let url = response.url().to_string();
    Err(RopsError::Error(format!(
        "{status} from {url}: {}",
        response.text()?
    )))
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

    #[test]
    fn block_manifest_is_a_template() {
        let source = "upstream: http://{{ block }}\nroutes:\n\
                      - name: main\n  protocols: [https]\n  paths: [/]\n  tags: ['{{ space }}']";
        let block = BlockConfig::render(source, "web", "quantmind").unwrap();
        assert_eq!(block.block_name().unwrap(), "web");
        let body = serde_json::to_value(block.body().unwrap()).unwrap();
        assert_eq!(body["routes"][0]["upstream"], "http://web");
        assert_eq!(body["routes"][0]["tags"], json!(["quantmind"]));
        let block = BlockConfig::render("subdomain: app.v2", "web", "quantmind").unwrap();
        assert_eq!(block.block_name().unwrap(), "app-v2");
    }

    #[test]
    fn html_block_needs_no_routes() {
        let block = BlockConfig::render("html: true\naccess: authenticated", "web", "q").unwrap();
        let body = serde_json::to_value(block.body().unwrap()).unwrap();
        assert_eq!(body["html"], true);
        assert_eq!(body["access"], "authenticated");
        assert!(body.get("routes").is_none());
        assert!(body.get("unknown").is_none());
    }

    #[test]
    fn block_manifest_refuses_unknown_fields() {
        let err = BlockConfig::render("html: true\nacces: private", "web", "q").unwrap_err();
        assert!(err.to_string().contains("acces"));
        // the block of a chart ignores them, as it always did
        assert!(config("name: web\nacces: private").body().is_ok());
    }

    #[test]
    fn block_directory_has_its_manifests() {
        let dir = tempfile::tempdir().unwrap();
        assert!(BlockConfig::load(dir.path(), "q").is_err());
        for name in ["b.yaml", "a.yaml", "notes.txt"] {
            fs::write(dir.path().join(name), "html: true").unwrap();
        }
        let blocks = BlockConfig::load(dir.path(), "q").unwrap();
        let names: Vec<_> = blocks.iter().map(|b| b.block_name().unwrap()).collect();
        assert_eq!(names, ["a", "b"]);
    }

    #[test]
    fn credential_goes_in_its_header() {
        let headers = |credential| {
            Metablock::new("https://api", credential, Client::new())
                .request(Method::GET, "https://api/v1/spaces".into())
                .build()
                .unwrap()
                .headers()
                .clone()
        };
        let key = headers(Credential::ApiKey("abc".into()));
        assert_eq!(key["x-metablock-api-key"], "abc");
        assert!(key.get("cookie").is_none());
        let session = headers(Credential::Session("xyz".into()));
        assert_eq!(session["cookie"], "metablock-jwt=xyz");
        assert!(session.get("x-metablock-api-key").is_none());
    }

    fn config(yaml: &str) -> BlockConfig {
        serde_yaml::from_str(yaml).unwrap()
    }

    #[test]
    fn block_name_is_given() {
        let block = config("name: code\nupstream: http://code\nroutes: []");
        assert_eq!(block.block_name().unwrap(), "code");
        let body = serde_json::to_value(&block).unwrap();
        assert_eq!(body["name"], "code");
        assert!(body.get("subdomain").is_none());
    }

    #[test]
    fn block_name_from_subdomain() {
        let block = config("subdomain: pgadmin.sso\nupstream: http://pgadmin\nroutes: []");
        assert_eq!(block.block_name().unwrap(), "pgadmin-sso");
        // only the subdomain is sent, the API takes the name from it
        let body = serde_json::to_value(&block).unwrap();
        assert_eq!(body["subdomain"], "pgadmin.sso");
        assert!(body.get("name").is_none());
    }

    #[test]
    fn block_tags_left_out_when_not_set() {
        let block = config("name: www\nupstream: http://www\nroutes: []");
        let body = serde_json::to_value(&block).unwrap();
        assert!(body.get("tags").is_none());
        let block = config("name: www\nupstream: http://www\nroutes: []\ntags: [web]");
        let body = serde_json::to_value(&block).unwrap();
        assert_eq!(body["tags"], serde_json::json!(["web"]));
    }

    #[test]
    fn block_use_cdn_is_sent() {
        let block = config("name: www\nupstream: http://www\nroutes: []\nuse_cdn: true");
        let body = serde_json::to_value(&block).unwrap();
        assert_eq!(body["use_cdn"], true);
    }

    #[test]
    fn block_needs_name_or_subdomain() {
        let block = config("upstream: http://nothing\nroutes: []");
        assert!(block.block_name().is_err());
    }

    #[test]
    fn block_space_defaults_to_settings() {
        let mut settings = Settings::default();
        settings.blocks.default_space = "quantmind".into();
        let block = config("name: www\nupstream: http://www\nroutes: []");
        assert_eq!(block.space_name(&settings), "quantmind");
        let block = config("name: www\nspace: metablock\nupstream: http://www\nroutes: []");
        assert_eq!(block.space_name(&settings), "metablock");
    }

    #[test]
    fn block_dry_run_calls_nothing() {
        // no API token and no API: a dry run only logs the request body
        let settings = Settings::default();
        let block = config("subdomain: pgadmin.sso\nupstream: http://pgadmin\nroutes: []");
        assert!(block.dry_run(&settings).is_ok());
        let block = config("upstream: http://nothing\nroutes: []");
        assert!(block.dry_run(&settings).is_err());
    }

    #[test]
    fn block_upstream_goes_to_the_routes() {
        let block = config(
            "name: code\nupstream: http://code\nroutes:\n\
             - name: public\n  protocols: [https]\n  paths: [/]\n\
             - name: api\n  protocols: [https]\n  paths: [/api]\n  upstream: http://api",
        );
        let body = serde_json::to_value(block.body().unwrap()).unwrap();
        assert!(body.get("upstream").is_none());
        assert_eq!(body["routes"][0]["upstream"], "http://code");
        assert_eq!(body["routes"][1]["upstream"], "http://api");
    }

    #[test]
    fn route_has_its_methods() {
        let source = "upstream: http://logs\nroutes:\n\
                      - name: push\n  protocols: [https]\n  paths: [/]\n  methods: [post]\n\
                      - name: read\n  protocols: [https]\n  paths: [/read]";
        let block = BlockConfig::render(source, "logs", "metablock").unwrap();
        let body = serde_json::to_value(block.body().unwrap()).unwrap();
        assert_eq!(body["routes"][0]["methods"], json!(["post"]));
        // a route of every method sends none
        assert!(body["routes"][1].get("methods").is_none());
    }

    #[test]
    fn route_needs_an_upstream() {
        let block =
            config("name: code\nroutes:\n- name: public\n  protocols: [https]\n  paths: [/]");
        assert!(block.body().is_err());
    }

    // Responses from the live API, the fields the structs do not use removed

    #[test]
    fn org_is_deserialized() {
        let org: Org = serde_json::from_str(
            r#"{"email":"admin@metablock.io","short_name":"metablock","full_name":"",
                "status":"created","id":"63b97d659eb7487c9cb287d68fcbb38a",
                "created":"2025-04-10T09:55:39.494335Z","additional_info":{}}"#,
        )
        .unwrap();
        assert_eq!(org.short_name, "metablock");
        assert_eq!(org.id, "63b97d659eb7487c9cb287d68fcbb38a");
    }

    #[test]
    fn block_list_is_deserialized() {
        let blocks: Vec<Block> = serde_json::from_str(
            r#"[{"id":"2a9a109290da48d9ae611793d812e5e6",
                 "service_id":"b66516e371dd488d909cb55cb41cfcb6","name":"code",
                 "space":{"cdn":"","hosted":true,"name":"quantmind",
                          "domain":"quantmind.com","id":"1904c2c1b2304672a98df556d4773f27",
                          "org_id":"63b97d659eb7487c9cb287d68fcbb38a","org_name":""},
                 "full_name":"code-quantmind","html":false,"root":false,"acme":true,
                 "domain":"code.quantmind.com","url":"https://code.quantmind.com"}]"#,
        )
        .unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].full_name, "code-quantmind");
        assert_eq!(blocks[0].space.name, "quantmind");
    }
}
