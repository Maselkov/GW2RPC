//! The addon's page in Nexus' options.

use crate::addon;
use gw2rpc_core::{api::ApiKeyStatus, localization::Language, settings::Settings};
use nexus::imgui::{InputText, Ui};
use std::sync::{Mutex, PoisonError};

const GREEN: [f32; 4] = [0.4, 0.9, 0.4, 1.0];
const YELLOW: [f32; 4] = [1.0, 0.8, 0.3, 1.0];

struct State {
    /// Texts are only applied once the user has finished typing.
    draft: Settings,
    show_secrets: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

pub fn render(ui: &Ui) {
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let state = state.get_or_insert_with(|| State {
        draft: addon::settings(),
        show_secrets: false,
    });

    let status = addon::status();
    let settings = &mut state.draft;
    let mut has_changed = false;

    let mut checkbox = |label: &str, value: &mut bool, help: &str| {
        has_changed |= ui.checkbox(label, value);
        tooltip(ui, help);
    };

    checkbox(
        "Show my status on Discord",
        &mut settings.show_status,
        "Turn this off to hide your status. The raid announcer keeps working.",
    );

    if !settings.show_status {
        ui.text_disabled("Your status is turned off");
    } else if status.is_connected {
        ui.text_colored(GREEN, "Connected to Discord");
    } else {
        ui.text_colored(YELLOW, "Not connected to Discord");
        ui.text_wrapped(
            "Make sure that the Discord desktop app is running. On Linux, you also need a bridge \
             between Wine and Discord. See the readme on github.com/Maselkov/GW2RPC.",
        );
    }

    heading(ui, "Presence");
    checkbox(
        "Show guild tag",
        &mut settings.show_guild_tag,
        "Needs an API key with the account and characters permissions.",
    );
    checkbox(
        "Show commander tag",
        &mut settings.show_commander_tag,
        "Shows on Discord when you are commanding a squad.",
    );
    checkbox(
        "Show mount",
        &mut settings.show_mount,
        "Shows which mount you are riding.",
    );
    checkbox(
        "Show party or squad size",
        &mut settings.show_group_size,
        "Shows how many players are in your group. Needs the Nexus addon RealTime API.",
    );

    heading(ui, "Points of interest");
    checkbox(
        "Show closest point of interest",
        &mut settings.show_point_of_interest,
        "Shows the point of interest closest to you.",
    );
    checkbox(
        "Also show it in WvW",
        &mut settings.show_point_of_interest_in_wvw,
        "Turn this off to keep your position in World vs. World private.",
    );
    checkbox(
        "Show chat code button",
        &mut settings.show_point_of_interest_button,
        "Adds a button that lets others copy the chat code.",
    );

    heading(ui, "Live map");
    checkbox(
        "Share my in-game position on the live map",
        &mut settings.share_position,
        "Shows everyone on gw2rpc.info/map where your character is, with your profession and mount,\n\
         about 30 seconds later and rounded to 30 metres. Only in the open world and in cities, never\n\
         in WvW, PvP or instances. Nothing is sent while this is off.",
    );
    if settings.share_position {
        checkbox(
            "Include my character name",
            &mut settings.share_name,
            "Shows the name of your character next to its position and lets others search for it.",
        );

        if status.is_sharing {
            ui.text_colored(GREEN, "You are on the live map");
        } else {
            ui.text_disabled("You are not on the live map right now");
        }
    }

    heading(ui, "Raid announcer");
    checkbox(
        "Announce when I tag up",
        &mut settings.announce_raids,
        "Posts to the webhooks below when you become commander. Does nothing without a webhook.",
    );
    checkbox(
        "Also announce in WvW",
        &mut settings.announce_in_wvw,
        "Turn this off to not post while you are in World vs. World.",
    );

    let secret = |label: &str, value: &mut String, help: &str| {
        InputText::new(ui, label, value)
            .password(!state.show_secrets)
            .build();
        let is_finished = ui.is_item_deactivated_after_edit();
        tooltip(ui, help);
        is_finished
    };

    has_changed |= secret(
        "Discord webhook URLs",
        &mut settings.webhooks,
        "Separate several URLs with commas. Anyone who knows a webhook URL can post to its channel.",
    );

    heading(ui, "Language and API key");
    has_changed |= language_combo(ui, &mut settings.language);
    has_changed |= secret(
        "Guild Wars 2 API key",
        &mut settings.api_key,
        "Shows your guild tag and region. Create a key with the account and characters\n\
         permissions on account.arena.net/applications. Separate the keys of several accounts\n\
         with commas.",
    );

    if let Some((color, text)) = describe(settings, status.api_key) {
        ui.text_colored(color, text);
    }

    ui.checkbox("Show webhook URLs and API key", &mut state.show_secrets);

    if has_changed {
        *settings = addon::change_settings(settings);
    }
}

fn heading(ui: &Ui, text: &str) {
    ui.spacing();
    ui.separator();
    ui.text_disabled(text);
}

fn tooltip(ui: &Ui, text: &str) {
    if ui.is_item_hovered() {
        ui.tooltip_text(text);
    }
}

fn language_combo(ui: &Ui, language: &mut Language) -> bool {
    let mut index = Language::ALL
        .iter()
        .position(|other| other == language)
        .unwrap_or_default();

    let has_changed = ui.combo("Language", &mut index, &Language::ALL, |language| {
        language.name().into()
    });
    tooltip(ui, "The language your status is shown in.");

    *language = Language::ALL.get(index).copied().unwrap_or_default();
    has_changed
}

fn describe(settings: &Settings, status: ApiKeyStatus) -> Option<([f32; 4], &'static str)> {
    if settings.api_key.trim().is_empty() {
        return None;
    }

    if settings.api_keys().is_empty() {
        return Some((YELLOW, "This is not an API key"));
    }

    match status {
        ApiKeyStatus::Unknown => None,
        ApiKeyStatus::Works => Some((GREEN, "The API key works")),
        ApiKeyStatus::Invalid => Some((YELLOW, "The API key was rejected")),
        ApiKeyStatus::MissingCharacters => Some((
            YELLOW,
            "No guild tag: the API key lacks the characters permission",
        )),
        ApiKeyStatus::OtherAccount => Some((
            YELLOW,
            "No guild tag: the API key belongs to a different account",
        )),
        ApiKeyStatus::Unavailable => Some((YELLOW, "The Guild Wars 2 API is unavailable")),
    }
}
