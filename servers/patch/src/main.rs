use axum::extract::Path;
use axum::http::header::USER_AGENT;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::IntoResponse;
use axum::routing::post;
use axum::{Router, routing::get};
use kawari::config::Config;
use kawari::config::get_config;
use kawari::constants::{SUPPORTED_BOOT_VERSION, SUPPORTED_EXPAC_VERSIONS, SUPPORTED_GAME_VERSION};
use physis::Version;
use physis::patchlist::{PatchEntry, PatchList, PatchListType};
use sha1_smol::Sha1;
use std::{cmp::Ordering, fs::read_dir, path::PathBuf};
use tokio::task::JoinSet;
use tower_http::services::ServeDir;

const BOUNDARY_ID: &str = "477D80B1_38BC_41d4_8B48_5273ADB89CAC";
const BOOT_ID: &str = "2b5cbc63";
const GAME_ID: &str = "4e9232b";

pub async fn list_patch_files(
    subdirectory: &str,
    game_version: &Version<'_>,
    config: &Config,
) -> Vec<(String, u64, String)> {
    let dir_path: PathBuf = [config.patch.patches_location.as_str(), subdirectory]
        .iter()
        .collect();
    // If the dir doesn't exist, pretend there is no patch files
    let Ok(dir) = read_dir(&dir_path) else {
        return Vec::new();
    };
    let mut entries: Vec<_> = dir.flatten().collect();
    entries.sort_by_key(|dir| dir.path());
    let mut game_patches: Vec<_> = entries
        .into_iter()
        .flat_map(|entry| {
            let Ok(meta) = entry.metadata() else {
                return vec![];
            };
            if meta.is_dir() {
                return vec![];
            }
            if meta.is_file() && entry.file_name().to_str().unwrap().contains(".patch") {
                return vec![entry.path()];
            }
            vec![]
        })
        .collect();
    game_patches.sort_by(|a, b| {
        // Ignore H/D in front of filenames
        let a_path = a
            .as_path()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        if a_path.starts_with("H") {
            return Ordering::Less;
        }
        let b_path = b
            .as_path()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        a_path.partial_cmp(&b_path).unwrap()
    }); // ensure we're actually installing them in the correct order
    let patches: Vec<String> = game_patches
        .iter()
        .map(|x| x.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();

    let mut set = JoinSet::new();
    for patch in patches {
        let patch_str: String = patch.clone();
        if game_version.0.partial_cmp(patch_str.as_str()).unwrap() == Ordering::Less {
            let filename: PathBuf = [dir_path.to_str().unwrap(), &*format!("{patch_str}.patch")]
                .iter()
                .collect();
            set.spawn(async move {
                let file = std::fs::File::open(&*filename).unwrap();
                let metadata = file.metadata().unwrap();

                let sha1 = Sha1::from(std::fs::read(&filename).unwrap())
                    .digest()
                    .to_string();

                (patch_str, metadata.len(), sha1)
            });
        }
    }

    set.join_all().await
}

/// Check if it's a valid patch client connecting
fn check_valid_patch_client(headers: &HeaderMap) -> bool {
    let Some(user_agent) = headers.get(USER_AGENT) else {
        return false;
    };

    // FFXIV_Patch is used by sqexPatch.dll
    user_agent == "FFXIV PATCH CLIENT" || user_agent == "FFXIV_Patch"
}

async fn verify_session(
    headers: HeaderMap,
    Path((platform, channel, game_version, sid)): Path<(String, String, String, String)>,
    body: String,
) -> impl IntoResponse {
    let config = get_config();

    if !check_valid_patch_client(&headers) {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    if !config.patch.supports_platform(&platform) {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    let mut headers = HeaderMap::new();
    headers.insert(
        "Content-Location",
        format!("ffxivpatch/{GAME_ID}/vercheck.dat")
            .parse()
            .unwrap(),
    );
    headers.insert(
        "X-Repository",
        "ffxivneo/win32/release/game".parse().unwrap(),
    );
    headers.insert("X-Patch-Module", "ZiPatch".parse().unwrap());
    headers.insert("X-Protocol", "http".parse().unwrap());
    headers.insert("X-Latest-Version", game_version.parse().unwrap());

    if config.tweaks.enforce_validity_checks {
        tracing::info!(
            "Verifying game components for {platform} {channel} {game_version} {body}..."
        );

        let body_parts: Vec<&str> = body.split('\n').collect();

        let expansion_versions = &body_parts[1..body_parts.len() - 1]; // last part is empty

        let game_version = Version(&game_version);

        for expansion_version in expansion_versions {
            let expac_version_parts: Vec<&str> = expansion_version.split('\t').collect();
            let expansion_index = expac_version_parts[0]
                .replace("ex", "")
                .parse::<usize>()
                .unwrap()
                - 1; // e.g. ex1 turns into 0
            let expansion_version = expac_version_parts[1];

            if Version(expansion_version) > Version(SUPPORTED_EXPAC_VERSIONS[expansion_index]) {
                tracing::warn!(
                    "{} {expansion_version} is above supported version {}! This means that Kawari needs to be updated to support this version, if you don't know how to please be patient with us. Thanks!",
                    expac_version_parts[0],
                    SUPPORTED_EXPAC_VERSIONS[expansion_index]
                );
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        }

        // Their version is too new
        if game_version > Version(SUPPORTED_GAME_VERSION) {
            tracing::warn!(
                "{game_version} is above supported game version {SUPPORTED_GAME_VERSION}! This means that Kawari needs to be updated to support this version, if you don't know how to please be patient with us. Thanks!"
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }

        // If we are up to date, yay!
        if game_version == Version(SUPPORTED_GAME_VERSION) {
            let mut headers = HeaderMap::new();
            headers.insert("X-Patch-Unique-Id", sid.parse().unwrap());

            return (headers).into_response();
        }

        if game_version < Version(SUPPORTED_GAME_VERSION) {
            tracing::warn!(
                "{game_version} is below supported game version {SUPPORTED_GAME_VERSION}!"
            );
        }

        // Their game version is too old, serve them patch files
        let mut send_patches = Vec::new();
        let patches = list_patch_files("game", &game_version, &config).await;

        let mut patch_length = 0;
        for (patch, size, sha1) in patches {
            send_patches.push(PatchEntry {
                url: format!("{}/download/game/{}.patch", config.patch.server_name, patch),
                version: patch,
                hash_block_size: size as i64,
                length: size as i64,
                size_on_disk: size as i64, // NOTE: wrong but it should be fine to lie
                hashes: vec![sha1],
                unknown_a: 19,
                unknown_b: 18,
            });
            patch_length += size;
        }

        // check expac versions
        for expansion_version in expansion_versions {
            let expac_version_parts: Vec<&str> = expansion_version.split('\t').collect();
            let expansion_name = expac_version_parts[0]; // e.g. ex1
            let expansion_version = expac_version_parts[1];

            let patches =
                list_patch_files(expansion_name, &Version(expansion_version), &config).await;

            for (patch, size, sha1) in patches {
                send_patches.push(PatchEntry {
                    url: format!(
                        "{}/download/{expansion_name}/{}.patch",
                        config.patch.server_name, patch
                    ),
                    version: patch,
                    hash_block_size: size as i64,
                    length: size as i64,
                    size_on_disk: size as i64, // NOTE: wrong but it should be fine to lie
                    hashes: vec![sha1],
                    unknown_a: 19,
                    unknown_b: 18,
                });
                patch_length += size;
            }
        }

        if !send_patches.is_empty() {
            headers.insert(
                "Content-Type",
                format!("multipart/mixed; boundary={BOUNDARY_ID}")
                    .parse()
                    .unwrap(),
            );
            headers.insert("X-Patch-Unique-Id", sid.parse().unwrap());

            let patch_list = PatchList {
                id: BOUNDARY_ID.to_string(),
                requested_version: game_version.to_string().clone(),
                content_location: format!("ffxivpatch/{GAME_ID}/metainfo/{}.http", game_version.0),
                patch_length,
                patches: send_patches,
            };
            let patch_list_str = patch_list.to_string(PatchListType::Game);
            return (headers, patch_list_str).into_response();
        } else {
            tracing::warn!(
                "We don't have the patch files to update the game client! Telling them its unsupported instead..."
            );

            // Tells the launcher that this version is unsupported
            return StatusCode::from_u16(410).unwrap().into_response();
        }
    }

    let mut headers = HeaderMap::new();
    headers.insert("X-Patch-Unique-Id", sid.parse().unwrap());

    (headers).into_response()
}

async fn verify_boot(
    headers: HeaderMap,
    Path((platform, channel, boot_version)): Path<(String, String, String)>,
) -> impl IntoResponse {
    let config = get_config();

    if !check_valid_patch_client(&headers) {
        tracing::warn!("Invalid patch client! {headers:#?}");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    if !config.patch.supports_platform(&platform) {
        tracing::warn!("Invalid platform! {platform}");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    let mut headers = HeaderMap::new();
    headers.insert(
        "Content-Location",
        format!("ffxivpatch/{BOOT_ID}/vercheck.dat")
            .parse()
            .unwrap(),
    );
    headers.insert(
        "X-Repository",
        "ffxivneo/win32/release/boot".parse().unwrap(),
    );
    headers.insert("X-Patch-Module", "ZiPatch".parse().unwrap());
    headers.insert("X-Protocol", "http".parse().unwrap());
    headers.insert("X-Latest-Version", boot_version.parse().unwrap());

    if config.tweaks.enforce_validity_checks {
        tracing::info!("Verifying boot components for {platform} {channel} {boot_version}...");

        let actual_boot_version = boot_version.split("?time").collect::<Vec<&str>>()[0];
        let boot_version = Version(actual_boot_version);

        // If we are up to date, yay!
        if boot_version == Version(SUPPORTED_BOOT_VERSION) {
            return (headers).into_response();
        }

        // Their version is too new
        if boot_version > Version(SUPPORTED_BOOT_VERSION) {
            tracing::warn!(
                "{boot_version} is above supported boot version {SUPPORTED_BOOT_VERSION}! This means that Kawari needs to be updated to support this version, if you don't know how to please be patient with us. Thanks!"
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }

        // check if we need any patching
        let mut send_patches = Vec::new();
        let patches = list_patch_files("boot", &boot_version, &config).await;

        let mut patch_length = 0;
        for (patch, size, sha1) in patches {
            send_patches.push(PatchEntry {
                url: format!("{}/download/boot/{}.patch", config.patch.server_name, patch),
                version: patch,
                hash_block_size: size as i64,
                length: size as i64,
                size_on_disk: size as i64, // NOTE: wrong but it should be fine to lie
                hashes: vec![sha1],
                unknown_a: 19,
                unknown_b: 18,
            });
            patch_length += size;
        }

        if !send_patches.is_empty() {
            headers.insert(
                "Content-Type",
                format!("multipart/mixed; boundary={BOUNDARY_ID}")
                    .parse()
                    .unwrap(),
            );

            let patch_list = PatchList {
                id: BOUNDARY_ID.to_string(),
                requested_version: boot_version.to_string().clone(),
                content_location: format!("ffxivpatch/{BOOT_ID}/metainfo/{}.http", boot_version.0),
                patch_length,
                patches: send_patches,
            };
            let patch_list_str = patch_list.to_string(PatchListType::Boot);
            return (headers, patch_list_str).into_response();
        } else {
            tracing::warn!(
                "We don't have the patch files to update the boot client! Telling them its unsupported instead..."
            );

            // Tells the launcher that this version is unsupported
            return StatusCode::from_u16(410).unwrap().into_response();
        }
    }

    (headers).into_response()
}

async fn fallback(uri: Uri) -> (StatusCode, String) {
    tracing::warn!("{}", uri);
    (StatusCode::NOT_FOUND, format!("No route for {uri}"))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let config = get_config();

    let app = Router::new()
        .route(
            "/http/{platform}/{channel}/{game_version}/{sid}",
            post(verify_session),
        )
        .route(
            "/http/{platform}/{channel}/{boot_version}/",
            get(verify_boot),
        )
        .nest_service("/download", ServeDir::new(&config.patch.patches_location))
        .fallback(fallback);

    let addr = config.patch.get_socketaddr();
    tracing::info!("Server started on {addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
