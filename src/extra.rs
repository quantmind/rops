use crate::{error::RopsResult, settings::Settings, utils};

#[derive(clap::Subcommand, Debug, Clone)]
pub enum ExtraCommand {
    /// Generate a strong cookie secret for OAuth2
    ///
    /// A random value to set as the cookie secret of a service such as OAuth2
    /// Proxy, which encrypts its session cookies with it.
    CookieSecret {
        /// Number of random bytes in the secret
        #[arg(short, long, default_value = "32")]
        length: usize,
    },
}

impl ExtraCommand {
    /// Run the extra command
    pub fn run(&self, _settings: &Settings) -> RopsResult<()> {
        match self {
            Self::CookieSecret { length } => {
                let secret = utils::random_base_64(*length)?;
                println!("Generated cookie secret: {}", secret);
                Ok(())
            }
        }
    }
}
