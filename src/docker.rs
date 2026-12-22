use crate::settings::Settings;
use crate::{
    error::{RopsError, RopsResult},
    utils::{StreamCommand, get_default_from_env},
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DockerSettings {
    #[serde(default = "_default_docker_files_path")]
    pub files_path: String,
    #[serde(default = "_default_docker_image_prefix")]
    pub image_prefix: Option<String>,
    #[serde(default = "_default_docker_image_branch_tag_prefix")]
    pub image_branch_tag_prefix: String,
    #[serde(default = "_default_docker_image_repo_url")]
    pub image_repo_url: String,
    #[serde(default = "_default_docker_git_sha_arg")]
    pub git_sha_arg: Option<String>,
}

impl Default for DockerSettings {
    fn default() -> Self {
        Self {
            files_path: _default_docker_files_path(),
            image_prefix: _default_docker_image_prefix(),
            image_branch_tag_prefix: _default_docker_image_branch_tag_prefix(),
            image_repo_url: _default_docker_image_repo_url(),
            git_sha_arg: _default_docker_git_sha_arg(),
        }
    }
}

fn _default_docker_files_path() -> String {
    get_default_from_env("DOCKER_FILES_PATH", "".into())
}
fn _default_docker_image_prefix() -> Option<String> {
    get_default_from_env("DOCKER_IMAGE_PREFIX", None)
}
fn _default_docker_image_branch_tag_prefix() -> String {
    get_default_from_env("DOCKER_IMAGE_BRANCH_TAG_PREFIX", "branch".into())
}
fn _default_docker_image_repo_url() -> String {
    get_default_from_env("DOCKER_IMAGE_REPO_URL", "".into())
}
fn _default_docker_git_sha_arg() -> Option<String> {
    get_default_from_env("DOCKER_GIT_SHA_ARG", None)
}
#[derive(clap::Subcommand, Debug, Clone)]
pub enum DockerCommand {
    /// Build a Docker image
    ///
    /// It builds `<name>.dockerfile` from the `files_path` directory, with the
    /// current directory as the build context. The image is named after it,
    /// with the `image_prefix` of the settings. With `git_sha_arg` in the
    /// settings, the commit is passed as that build argument.
    Build {
        /// Image name
        name: String,
        /// Path to the Dockerfile
        #[arg(short, long)]
        dockerfile: Option<String>,
        /// Also tag the image with the url of the registry
        #[arg(long, action = clap::ArgAction::SetTrue)]
        tag_url: bool,
        /// Build arguments, as key=value
        #[arg(short, long, num_args = 1..)]
        build_args: Vec<String>,
    },
    /// Push a Docker image to the registry
    ///
    /// It tags the image already built with `rops docker build` with the branch
    /// and the commit, and pushes it to the `image_repo_url` of the settings.
    Push {
        /// Image name
        name: String,
        /// Add architecture suffix to image tag (e.g. -amd64, -arm64)
        #[arg(long, action = clap::ArgAction::SetTrue)]
        arch: bool,
    },
    /// Join the amd64 and arm64 images under one tag
    ///
    /// It creates and pushes a manifest, so the same tag runs on both
    /// architectures. The two images have to be in the registry already, pushed
    /// with `rops docker push --arch`. On the default branch it updates the
    /// `latest` tag too.
    Manifest {
        /// Image name
        name: String,
    },
}

impl DockerCommand {
    /// Run the Docker command
    pub fn run(&self, settings: &Settings) -> RopsResult<()> {
        match self {
            Self::Build {
                name,
                dockerfile,
                build_args,
                tag_url,
            } => {
                let dockerfile = self.get_dockerfile(name, dockerfile, settings);
                let image_name = settings.get_repo_name(name);
                let mut build_args = build_args.clone();
                // Add the git sha arg if settings is set
                if let Some(git_sha_arg) = &settings.docker.git_sha_arg {
                    build_args.push(format!("{}={}", git_sha_arg, settings.git.sha));
                }

                // Prepare the Docker build command
                // Disable default BuildKit attestations: with them the pushed
                // per-arch image is a manifest list, which `docker manifest create`
                // rejects as a source. Ignored by the legacy builder.
                let mut command = Command::new("docker");
                command
                    .env("BUILDX_NO_DEFAULT_ATTESTATIONS", "1")
                    .arg("build")
                    .arg("-f")
                    .arg(&dockerfile)
                    .arg("-t")
                    .arg(&image_name);

                if *tag_url {
                    command.arg("-t").arg(settings.get_repo_url(name));
                }

                command.arg("."); // Build context

                // Add build arguments
                for arg in build_args {
                    command.arg("--build-arg").arg(arg);
                }

                if StreamCommand::new(command).run()? {
                    Ok(())
                } else {
                    Err(RopsError::DockerError("Docker build failed".to_string()))
                }
            }
            Self::Push { name, arch } => {
                let image_name = settings.get_repo_name(name);
                let tag = self.get_push_tag(name, *arch, settings);

                let mut command = Command::new("docker");
                command
                    .arg("tag")
                    .arg(&image_name) // Correct image name
                    .arg(&tag);

                if !StreamCommand::new(command).run()? {
                    return Err(RopsError::DockerError(format!(
                        "Docker tag failed for {}",
                        tag
                    )));
                }

                // Push all tags with --all-tags flag
                let mut command = Command::new("docker");
                command // Disable Docker BuildKit
                    .arg("push")
                    .arg(&tag);

                if StreamCommand::new(command).run()? {
                    Ok(())
                } else {
                    Err(RopsError::DockerError("Docker push failed".to_string()))
                }
            }
            Self::Manifest { name } => {
                let manifest_tag = self.get_push_tag(name, false, settings);
                let amd64_tag = format!("{}-amd64", manifest_tag);
                let arm64_tag = format!("{}-arm64", manifest_tag);
                self.push_manifest(&manifest_tag, &amd64_tag, &arm64_tag)?;
                if let Some(latest_tag) = self.get_latest_tag(name, settings) {
                    self.push_manifest(&latest_tag, &amd64_tag, &arm64_tag)?;
                }
                Ok(())
            }
        }
    }

    fn push_manifest(
        &self,
        manifest_tag: &str,
        amd64_tag: &str,
        arm64_tag: &str,
    ) -> RopsResult<()> {
        // Create the manifest
        let mut manifest_create = Command::new("docker");
        manifest_create
            .arg("manifest")
            .arg("create")
            .arg("-a")
            .arg(manifest_tag)
            .arg(amd64_tag)
            .arg(arm64_tag);

        if !StreamCommand::new(manifest_create).run()? {
            return Err(RopsError::DockerError(
                "Docker manifest create failed".to_string(),
            ));
        }

        // Annotate the manifest for amd64
        let mut manifest_annotate_amd64 = Command::new("docker");
        manifest_annotate_amd64
            .arg("manifest")
            .arg("annotate")
            .arg(manifest_tag)
            .arg(amd64_tag)
            .arg("--os")
            .arg("linux")
            .arg("--arch")
            .arg("amd64");

        if !StreamCommand::new(manifest_annotate_amd64).run()? {
            return Err(RopsError::DockerError(
                "Docker manifest annotate for amd64 failed".to_string(),
            ));
        }

        // Annotate the manifest for arm64
        let mut manifest_annotate_arm64 = Command::new("docker");
        manifest_annotate_arm64
            .arg("manifest")
            .arg("annotate")
            .arg(manifest_tag)
            .arg(arm64_tag)
            .arg("--os")
            .arg("linux")
            .arg("--arch")
            .arg("arm64");

        if !StreamCommand::new(manifest_annotate_arm64).run()? {
            return Err(RopsError::DockerError(
                "Docker manifest annotate for arm64 failed".to_string(),
            ));
        }

        // Push the manifest
        let mut manifest_push = Command::new("docker");
        manifest_push.arg("manifest").arg("push").arg(manifest_tag);

        if StreamCommand::new(manifest_push).run()? {
            log::info!("Docker manifest pushed successfully: {}", manifest_tag);
            Ok(())
        } else {
            Err(RopsError::DockerError(
                "Docker manifest push failed".to_string(),
            ))
        }
    }

    /// Get the Dockerfile path
    fn get_dockerfile(
        &self,
        name: &str,
        dockerfile: &Option<String>,
        settings: &Settings,
    ) -> String {
        dockerfile.clone().unwrap_or_else(|| {
            let mut path = Path::new(&settings.docker.files_path).join(name);
            path.set_extension("dockerfile");
            path.to_string_lossy().to_string()
        })
    }

    fn get_push_tag(&self, name: &str, arch: bool, settings: &Settings) -> String {
        let repo_url = settings.get_repo_url(name);
        let arch_suffix = if arch {
            format!("-{}", settings.system.arch)
        } else {
            String::new()
        };
        format!("{}:{}{}", repo_url, settings.get_git_tag(), arch_suffix)
    }

    fn get_latest_tag(&self, name: &str, settings: &Settings) -> Option<String> {
        if settings.git.is_default_branch() {
            let repo_url = settings.get_repo_url(name);
            return Some(format!("{}:latest", repo_url));
        }
        None
    }
}
