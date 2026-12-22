use crate::{
    error::{RopsError, RopsResult},
    settings::Settings,
    utils::as_true,
};
use reqwest::{
    Method,
    blocking::{Client, Response},
};
use serde::{Deserialize, Serialize};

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
    pub routes: Vec<Route>,
    /// Left out of the request when not set, the API refuses a null list
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub root: bool,
    #[serde(default)]
    pub html: bool,
    #[serde(default)]
    pub use_cdn: bool,
}

#[derive(Debug, Default, Clone, Deserialize, Serialize)]
pub struct Route {
    pub name: String,
    pub protocols: Vec<String>,
    pub paths: Vec<String>,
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
    pub config: serde_json::Value, // Use serde_json::Value for flexible plugin configuration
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
        for route in body.routes.iter_mut() {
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
    use super::{Block, BlockConfig, Credential, Metablock, Org};
    use crate::settings::Settings;
    use reqwest::{Method, blocking::Client};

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
