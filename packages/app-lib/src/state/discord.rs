use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use discord_rich_presence::{
    DiscordIpc, DiscordIpcClient,
    activity::{Activity, Assets, Button, Timestamps},
};
use sqlx::SqlitePool;

use crate::state::{ModLoader, ProcessManager};

const DISCORD_CLIENT_ID: &str = "1578823224882630666";
const LARGE_IMAGE_KEY: &str = "mylaris_logo";
const LARGE_IMAGE_TEXT: &str = concat!("Mylaris Launcher v", env!("CARGO_PKG_VERSION"));
const REPO_BUTTON_LABEL: &str = "Mylaris Launcher";
const REPO_BUTTON_URL: &str = "https://github.com/mylaris/Mylaris-Launcher";
const RECONNECT_INTERVAL: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscordInstancePresence {
    pub instance_name: String,
    pub game_version: String,
    pub loader: ModLoader,
    pub start_timestamp: i64,
    pub extra_running_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiscordPresenceState {
    Idle,
    Playing(DiscordInstancePresence),
}

pub(crate) fn format_playing_details(info: &DiscordInstancePresence) -> String {
    if info.extra_running_count > 0 {
        format!(
            "Playing {} (+{} more)",
            info.instance_name, info.extra_running_count
        )
    } else {
        format!("Playing {}", info.instance_name)
    }
}

pub(crate) fn format_playing_state(info: &DiscordInstancePresence) -> String {
    if info.game_version.is_empty() {
        info.loader.display_name().to_string()
    } else if info.loader == ModLoader::Vanilla {
        format!("Minecraft {}", info.game_version)
    } else {
        format!("{} {}", info.loader.display_name(), info.game_version)
    }
}

pub struct DiscordGuard {
    client: Arc<Mutex<DiscordIpcClient>>,
    connected: Arc<AtomicBool>,
}

impl DiscordGuard {
    /// Initialize discord IPC client, and attempt to connect to it
    /// If it fails, it will still return a DiscordGuard, but the client will be unconnected
    pub fn init() -> crate::Result<DiscordGuard> {
        let dipc = DiscordIpcClient::new(DISCORD_CLIENT_ID);

        Ok(DiscordGuard {
            client: Arc::new(Mutex::new(dipc)),
            connected: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    /// If the client failed connecting during init(), this will check for connection and attempt to reconnect
    /// This MUST be called first in any client method that requires a connection, because those can PANIC if the client is not connected
    /// (No connection is different than a failed connection, the latter will not panic and can be retried)
    pub async fn retry_if_not_ready(&self) -> bool {
        if self.is_connected() {
            return true;
        }
        let client = Arc::clone(&self.client);
        let connected = Arc::clone(&self.connected);
        tokio::task::spawn_blocking(move || {
            let mut client = match client.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            if !connected.load(Ordering::Relaxed) {
                if client.connect().is_ok() {
                    connected.store(true, Ordering::Relaxed);
                    return true;
                }
                return false;
            }
            true
        })
        .await
        .unwrap_or(false)
    }

    /// Set the Rich Presence state.
    /// First checks if discord is disabled, and if so, clears the activity instead.
    pub async fn set_presence(
        &self,
        presence: DiscordPresenceState,
        reconnect_if_fail: bool,
        pool: &SqlitePool,
    ) -> crate::Result<()> {
        let settings = crate::state::Settings::get(pool).await?;
        if !settings.discord_rpc {
            self.clear_activity(true).await
        } else {
            self.force_set_presence(presence, reconnect_if_fail).await
        }
    }

    /// Sets the Rich Presence state regardless of settings.
    pub async fn force_set_presence(
        &self,
        presence: DiscordPresenceState,
        reconnect_if_fail: bool,
    ) -> crate::Result<()> {
        if !self.retry_if_not_ready().await {
            return Ok(());
        }

        let client = Arc::clone(&self.client);
        let connected = Arc::clone(&self.connected);
        tokio::task::spawn_blocking(move || {
            let buttons =
                vec![Button::new(REPO_BUTTON_LABEL, REPO_BUTTON_URL)];
            let (details, state_text, assets, timestamps) = match &presence {
                DiscordPresenceState::Idle => (
                    "In the launcher".to_string(),
                    "Idle".to_string(),
                    Assets::new()
                        .large_image(LARGE_IMAGE_KEY)
                        .large_text(LARGE_IMAGE_TEXT),
                    None,
                ),
                DiscordPresenceState::Playing(info) => (
                    format_playing_details(info),
                    format_playing_state(info),
                    Assets::new()
                        .large_image(LARGE_IMAGE_KEY)
                        .large_text(LARGE_IMAGE_TEXT)
                        .small_image(info.loader.as_str())
                        .small_text(info.loader.display_name()),
                    Some(Timestamps::new().start(info.start_timestamp)),
                ),
            };

            let mut activity = Activity::new()
                .details(&details)
                .state(&state_text)
                .assets(assets)
                .buttons(buttons);
            if let Some(ts) = timestamps {
                activity = activity.timestamps(ts);
            }

            let mut client = match client.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            let res = client.set_activity(activity.clone());

            if reconnect_if_fail {
                if res.is_err() {
                    if let Err(err) = client.reconnect() {
                        connected.store(false, Ordering::Relaxed);
                        return Err(err.into());
                    }
                    if let Err(err) = client.set_activity(activity) {
                        connected.store(false, Ordering::Relaxed);
                        return Err(err.into());
                    }
                }
            } else if let Err(err) = res {
                connected.store(false, Ordering::Relaxed);
                return Err(err.into());
            }
            Ok::<(), crate::Error>(())
        })
        .await??;
        Ok(())
    }

    /// Set the activity to the given message
    /// First checks if discord is disabled, and if so, clear the activity instead
    pub async fn set_activity(
        &self,
        msg: &str,
        reconnect_if_fail: bool,
        pool: &SqlitePool,
    ) -> crate::Result<()> {
        let settings = crate::state::Settings::get(pool).await?;
        if !settings.discord_rpc {
            Ok(self.clear_activity(true).await?)
        } else {
            Ok(self.force_set_activity(msg, reconnect_if_fail).await?)
        }
    }

    /// Sets the activity to the given message, regardless of if discord is disabled or offline
    /// Should not be used except for in the above method, or if it is already known that discord is enabled (specifically for state initialization) and we are connected to the internet
    pub async fn force_set_activity(
        &self,
        msg: &str,
        reconnect_if_fail: bool,
    ) -> crate::Result<()> {
        // Attempt to connect if not connected. Do not continue if it fails, as the client.set_activity can panic if it never was connected
        if !self.retry_if_not_ready().await {
            return Ok(());
        }

        let client = Arc::clone(&self.client);
        let connected = Arc::clone(&self.connected);
        let msg = msg.to_string();
        tokio::task::spawn_blocking(move || {
            let activity = Activity::new()
                .state(&msg)
                .assets(
                    Assets::new()
                        .large_image(LARGE_IMAGE_KEY)
                        .large_text(LARGE_IMAGE_TEXT),
                )
                .buttons(vec![Button::new(REPO_BUTTON_LABEL, REPO_BUTTON_URL)]);

            let mut client = match client.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            let res = client.set_activity(activity.clone());

            if reconnect_if_fail {
                if res.is_err() {
                    if let Err(err) = client.reconnect() {
                        connected.store(false, Ordering::Relaxed);
                        return Err(err.into());
                    }
                    if let Err(err) = client.set_activity(activity) {
                        connected.store(false, Ordering::Relaxed);
                        return Err(err.into());
                    }
                }
            } else if let Err(err) = res {
                connected.store(false, Ordering::Relaxed);
                return Err(err.into());
            }
            Ok::<(), crate::Error>(())
        })
        .await??;
        Ok(())
    }

    /// Clear the activity entirely ('disabling' the RPC until the next set_activity)
    pub async fn clear_activity(
        &self,
        reconnect_if_fail: bool,
    ) -> crate::Result<()> {
        // Attempt to connect if not connected. Do not continue if it fails, as the client.clear_activity can panic if it never was connected
        if !self.retry_if_not_ready().await {
            return Ok(());
        }

        let client = Arc::clone(&self.client);
        let connected = Arc::clone(&self.connected);
        tokio::task::spawn_blocking(move || {
            let mut client = match client.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            let res = client.clear_activity();

            if reconnect_if_fail {
                if res.is_err() {
                    if let Err(err) = client.reconnect() {
                        connected.store(false, Ordering::Relaxed);
                        return Err(err.into());
                    }
                    if let Err(err) = client.clear_activity() {
                        connected.store(false, Ordering::Relaxed);
                        return Err(err.into());
                    }
                }
            } else if let Err(err) = res {
                connected.store(false, Ordering::Relaxed);
                return Err(err.into());
            }
            Ok::<(), crate::Error>(())
        })
        .await??;
        Ok(())
    }

    /// Clear the activity, but if there is a running profile, set the activity to that instead
    pub async fn clear_to_default(
        &self,
        reconnect_if_fail: bool,
        pool: &SqlitePool,
        process_manager: &ProcessManager,
    ) -> crate::Result<()> {
        let settings = crate::state::Settings::get(pool).await?;
        if !settings.discord_rpc {
            tracing::debug!("Discord is disabled, clearing activity");
            return self.clear_activity(true).await;
        }

        let running_instances = process_manager.get_all();
        if let Some(existing_child) = running_instances.first() {
            let (game_version, loader) = match crate::state::instances::adapters::sqlite::instance_rows::get_instance_metadata_by_id(
                &existing_child.instance_id,
                pool,
            )
            .await
            {
                Ok(Some(record)) => (
                    record.applied_content_set.game_version,
                    record.applied_content_set.loader,
                ),
                _ => (String::new(), ModLoader::Vanilla),
            };

            let info = DiscordInstancePresence {
                instance_name: existing_child.instance_name.clone(),
                game_version,
                loader,
                start_timestamp: existing_child.start_time.timestamp(),
                extra_running_count: running_instances.len().saturating_sub(1),
            };
            self.force_set_presence(
                DiscordPresenceState::Playing(info),
                reconnect_if_fail,
            )
            .await?;
        } else {
            self.force_set_presence(
                DiscordPresenceState::Idle,
                reconnect_if_fail,
            )
            .await?;
        }
        Ok(())
    }

    /// Periodically attempts to reconnect Discord IPC when Discord starts after the launcher.
    pub fn spawn_reconnect_loop(state: Arc<crate::State>) {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(RECONNECT_INTERVAL);
            interval.tick().await;
            loop {
                interval.tick().await;
                if state.presence.discord_rpc.is_connected() {
                    continue;
                }
                if let Ok(settings) = crate::state::Settings::get(&state.pool).await
                    && settings.discord_rpc
                {
                    let _ = state
                        .presence
                        .discord_rpc
                        .clear_to_default(
                            true,
                            &state.pool,
                            &state.process_manager,
                        )
                        .await;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(
        name: &str,
        version: &str,
        loader: ModLoader,
        extra: usize,
    ) -> DiscordInstancePresence {
        DiscordInstancePresence {
            instance_name: name.to_string(),
            game_version: version.to_string(),
            loader,
            start_timestamp: 1_700_000_000,
            extra_running_count: extra,
        }
    }

    #[test]
    fn formats_single_and_multiple_instances() {
        assert_eq!(
            format_playing_details(&sample("Prominence", "1.20.1", ModLoader::Fabric, 0)),
            "Playing Prominence"
        );
        assert_eq!(
            format_playing_details(&sample("Prominence", "1.20.1", ModLoader::Fabric, 2)),
            "Playing Prominence (+2 more)"
        );
    }

    #[test]
    fn formats_state_for_vanilla_modded_and_empty_version() {
        assert_eq!(
            format_playing_state(&sample("Survival", "1.21.4", ModLoader::Vanilla, 0)),
            "Minecraft 1.21.4"
        );
        assert_eq!(
            format_playing_state(&sample("Modpack", "1.21.1", ModLoader::NeoForge, 0)),
            "NeoForge 1.21.1"
        );
        assert_eq!(
            format_playing_state(&sample("Custom", "", ModLoader::Quilt, 0)),
            "Quilt"
        );
        assert_eq!(
            format_playing_state(&sample("Classic", "", ModLoader::Vanilla, 0)),
            "Vanilla"
        );
    }
}
