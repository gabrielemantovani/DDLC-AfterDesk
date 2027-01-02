//! Building the request payload sent to the model.

use serde_json::{Value, json};

use super::privacy;
use super::response::tidy_saying;
use crate::character::{Character, prompts};
use crate::config::{ApiProvider, Config, GEMINI_MODELS};
use crate::history::ChatEntry;

/// At least this many of the most recent history entries are sent as proper multi-turn
/// messages (~3 exchanges). Anything older is part of the system prompt.
const RECENT_TURNS: usize = 6;
/// In a chat longer than this, the line between the two and the start of what is sent move
/// this many entries at a time. In between, each message only adds to the one before, and services answer sooner
/// when they have seen the beginning already.
const HISTORY_STEP: usize = 20;
/// How much of the conversation is sent, in characters (~50,000 tokens): room for months of
/// chat within what the free models can read.
const HISTORY_CHARS: usize = 200_000;

/// How many older moments come back to her with a message, and how much of each.
const RECALLED: usize = 4;
const RECALLED_CHARS: usize = 300;

/// OpenRouter's router that picks any free model able to take the request: the last
/// resort, as free models come and go and are often rate-limited upstream.
pub const FREE_ROUTER: &str = "openrouter/free";

/// OpenRouter's free models for chat, in the order they are tried.
const FREE_CHAT: [&str; 2] = ["prime-intellect/intellect-4:free", "~z-ai/glm-latest:free"];
/// Asked after those and Gemini. With the user's own Google key on OpenRouter it has its
/// own limits, so it can answer while the others are full.
const FREE_SPARE: &str = "google/gemma-4-31b-it:free";
/// One more for private mode, which rules out most of the others: its provider keeps nothing.
const FREE_PRIVATE: &str = "recursive/flint-v1.1:free";

/// Google's own API, in the `chat/completions` format.
const GEMINI_URL: &str = "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions";

/// Groq: small free limits, but very fast and on hardware of its own, so it isn't full when
/// the others are.
pub const GROQ_URL: &str = "https://api.groq.com/openai/v1/chat/completions";
const GROQ_MODEL: &str = "qwen/qwen3.8-27b";
/// Its free 8000 tokens a minute cover the prompt and the longest
/// reply allowed, so all of them are kept short.
const GROQ_MAX_TOKENS: u32 = 2500;
const GROQ_HISTORY: u32 = 6;
const GROQ_MEMORIES: usize = 20;
/// The wire format of an endpoint, told apart by its URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiFormat {
    /// `.../v1/responses`
    Responses,
    /// `.../v1/chat/completions` (most local servers only offer this one)
    ChatCompletions,
}

impl ApiFormat {
    pub fn of(url: &str) -> Self {
        if url.trim().trim_end_matches('/').ends_with("/chat/completions") {
            ApiFormat::ChatCompletions
        } else {
            ApiFormat::Responses
        }
    }

    /// The payload field limiting the reply length.
    pub fn token_key(self) -> &'static str {
        match self {
            ApiFormat::Responses => "max_output_tokens",
            ApiFormat::ChatCompletions => "max_tokens",
        }
    }
}

/// Where and how to send a request.
#[derive(Debug, Clone)]
pub struct Endpoint {
    pub url: String,
    pub api_key: String,
    pub format: ApiFormat,
    /// Requests are prepared by [`privacy::protect`].
    pub private: bool,
}

impl Endpoint {
    pub fn new(url: impl Into<String>, api_key: impl Into<String>) -> Self {
        let url = url.into();
        Self {
            format: ApiFormat::of(&url),
            url,
            api_key: api_key.into(),
            private: false,
        }
    }

    pub fn from_config(config: &Config) -> Self {
        let url = match config.api {
            ApiProvider::OpenAi => "https://api.openai.com/v1/responses".to_string(),
            ApiProvider::OpenRouter => "https://openrouter.ai/api/v1/responses".to_string(),
            ApiProvider::Custom => config.custom_endpoint.trim().to_string(),
        };
        Self::new(url, config.api_key.trim()).with_privacy(config)
    }

    pub fn gemini(config: &Config) -> Self {
        Self::new(GEMINI_URL, config.gemini_key.trim()).with_privacy(config)
    }

    pub fn groq(config: &Config) -> Self {
        Self::new(GROQ_URL, config.groq_key.trim()).with_privacy(config)
    }

    fn with_privacy(self, config: &Config) -> Self {
        Self { private: config.private_mode, ..self }
    }
}

/// Snapshot of everything needed to build a prompt.
#[derive(Debug, Clone)]
pub struct RequestContext {
    pub character: Character,
    pub preset: String,
    pub pronouns: String,
    pub language: String,
    pub model: String,
    pub max_tokens: u32,
    pub history_size: u32,
    pub format: ApiFormat,
    /// OpenRouter's own fields (reasoning effort) are added.
    pub openrouter: bool,
    /// Lasting facts about the user, oldest first.
    pub memories: Vec<String>,
    /// How many older ones were left out (the rest keep their numbers).
    pub first_memory: usize,
    /// Another club member who takes part in this reply.
    pub visitor: Option<Character>,
    /// The others in a group chat. Empty while there is a visitor.
    pub group: Vec<Character>,
    /// About this one reply, such as how long it should be. Not kept in the history.
    pub note: String,
    /// Earlier entries that have to do with the message, best first, by their number.
    pub recalled: Vec<usize>,
}

impl RequestContext {
    pub fn from_config(config: &Config) -> Self {
        Self {
            character: config.character,
            preset: config.behaviour_preset.clone(),
            pronouns: config.pronouns.clone(),
            language: config.language.clone(),
            model: config.model.clone(),
            max_tokens: config.max_tokens,
            history_size: config.message_history_size,
            format: Endpoint::from_config(config).format,
            openrouter: config.api == ApiProvider::OpenRouter,
            memories: Vec::new(),
            first_memory: 0,
            visitor: None,
            group: config.group.clone(),
            recalled: Vec::new(),
            note: String::new(),
        }
    }

    /// Builds the `v1/responses` or `v1/chat/completions` payload.
    ///
    /// `history` must not include the current interaction, which is passed separately.
    pub fn build_payload(&self, history: &[ChatEntry], current: &ChatEntry) -> Value {
        let total = history.len();
        let oldest = total.saturating_sub(self.history_size as usize);
        let mut room = HISTORY_CHARS;
        let fitting = history[oldest..].iter().rev().take_while(|entry| {
            let size = self.format_entry(entry).len();
            let fits = size <= room;
            room = room.saturating_sub(size);
            fits
        });
        let mut start = total - fitting.count();
        if start > oldest {
            start = start.next_multiple_of(HISTORY_STEP).min(total);
        }
        let mut recent_start = total.saturating_sub(RECENT_TURNS);
        if recent_start > HISTORY_STEP {
            recent_start = recent_start / HISTORY_STEP * HISTORY_STEP;
        }
        let recent_start = recent_start.max(start);

        let mut system =
            prompts::system_prompt(self.character, &self.preset, &self.pronouns, &self.language);
        if self.character == Character::Monika {
            system.push_str(&crate::character::changes::known());
        }
        // What stays the same comes first: services reuse their work on an unchanged start.
        if recent_start > start {
            system.push_str("\n\nConversation so far:\n");
            for entry in &history[start..recent_start] {
                system.push_str(&self.format_entry(entry));
                system.push('\n');
            }
        }
        if !self.memories.is_empty() {
            system.push_str(&format!("\n\n{} remembers about the user:\n", self.character.name()));
            for (i, fact) in self.memories.iter().enumerate() {
                system.push_str(&format!("{}. {fact}\n", self.first_memory + i + 1));
            }
        }
        if let Some(visitor) = self.visitor {
            system.push_str(&prompts::visit_prompt(self.character, visitor));
        }
        if !self.group.is_empty() {
            system.push_str(&prompts::group_prompt(self.character, &self.group));
        }
        let guests: Vec<Character> = self.visitor.into_iter().chain(self.group.clone()).collect();
        let speakers = Some(self.character).filter(|_| !guests.is_empty());

        let mut messages = vec![json!({ "role": "system", "content": system })];
        for entry in history[recent_start..]
            .iter()
            .chain(std::iter::once(current))
        {
            messages.push(match entry {
                ChatEntry::UserAction { timestamp, action } => {
                    json!({ "role": "user", "content": format!("[{}] {action}", clock(timestamp)) })
                }
                response => json!({ "role": "assistant", "content": response_json(response, self.character, speakers) }),
            });
        }
        // Models copy their earlier replies more than they follow rules far above.
        if let Some(Value::String(text)) = messages.last_mut().map(|m| &mut m["content"]) {
            let name = self.character.name();
            text.push_str(&self.what_comes_back(&history[..recent_start]));
            if let ChatEntry::UserAction { timestamp, .. } = current
                && let Some(now) = crate::util::local_time(timestamp)
            {
                text.push_str(&format!(
                    "\n(The user's clock says it is {}, {}, whatever was said before.)",
                    now.format("%A %-d %B %Y, %H:%M"),
                    crate::util::part_of_day(now)
                ));
            }
            text.push_str(&format!(
                "\n(\"user_replies\" is what the user answers {name}: the user is \"I\" and {name} is \
                 \"you\". Never put {name}'s own words or plans there. What {name} doesn't know \
                 about the user, their files or their past, she doesn't invent. {})",
                self.note
            ));
        }

        let messages_key = match self.format {
            ApiFormat::Responses => "input",
            ApiFormat::ChatCompletions => "messages",
        };
        let mut payload = json!({ "model": self.model, messages_key: messages });
        if self.max_tokens > 0 {
            payload[self.format.token_key()] = json!(self.max_tokens);
        }
        if self.openrouter {
            // Nearly every free model thinks before answering, and thinking shares the
            // token limit with the reply: long thinking cut replies off mid-JSON.
            payload["reasoning"] = json!({ "effort": "low" });
        }
        if self.format == ApiFormat::ChatCompletions && self.model.starts_with("gemini") {
            payload["reasoning_effort"] = json!("low");
        }
        if !guests.is_empty() {
            let (field, schema) = schema_field(self.format, self.character, &guests);
            payload[field] = schema;
        }
        payload
    }

    /// The few older moments that belong to the message, oldest first.
    fn what_comes_back(&self, older: &[ChatEntry]) -> String {
        let mut picked: Vec<usize> =
            self.recalled.iter().copied().filter(|i| *i < older.len()).take(RECALLED).collect();
        if picked.is_empty() {
            return String::new();
        }
        picked.sort_unstable();
        let mut text = format!(
            "\n(This reminds {} of earlier moments. She uses them only if they fit:",
            self.character.name()
        );
        for i in picked {
            let entry = self.format_entry(&older[i]);
            let cut: String = entry.chars().take(RECALLED_CHARS).collect();
            text.push_str(&format!("\n{cut}{}", if cut.len() < entry.len() { "..." } else { "" }));
        }
        text + ")"
    }

    /// One-line summary of an entry for the "Conversation so far" section.
    fn format_entry(&self, entry: &ChatEntry) -> String {
        match entry {
            ChatEntry::UserAction { timestamp, action } => {
                format!("[{}] {action}", clock(timestamp))
            }
            ChatEntry::CharacterResponse {
                timestamp,
                sayings,
                expression,
                pose,
                ..
            } => {
                let mut out = format!("[{}] {}", clock(timestamp), self.character.name());
                let looks: Vec<&str> = [expression.as_str(), pose.as_str()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect();
                if !looks.is_empty() {
                    out.push_str(&format!(" ({})", looks.join(", ")));
                }
                out.push_str(": ");
                let tidied = sayings.iter().flat_map(|s| tidy_saying(s, self.character));
                out.push_str(&tidied.collect::<Vec<_>>().join(" "));
                out
            }
        }
    }
}

/// Every model worth asking for a message, in order: one is only asked if the ones before
/// it failed or went silent.
///
/// Chat starts with the chosen model; free ones have the other free models behind them,
/// then Gemini and Groq if there are keys, then the spares.
pub fn routes(
    config: &Config,
    visitor: Option<Character>,
    note: &str,
    memories: &[String],
    history: &[ChatEntry],
    current: &ChatEntry,
) -> Vec<(Endpoint, Value)> {
    let base = RequestContext {
        memories: memories.to_vec(),
        note: note.to_string(),
        recalled: crate::history::recall(history, current),
        visitor,
        group: if visitor.is_some() { Vec::new() } else { config.group.clone() },
        ..RequestContext::from_config(config)
    };
    let on_openrouter = config.api == ApiProvider::OpenRouter;
    let chosen = &config.model;
    let free = on_openrouter && chosen.ends_with(":free");
    let backups: &[&str] = if free { &FREE_CHAT } else { &[] };
    let route = |endpoint: Endpoint, model: &str| {
        let google = endpoint.url == GEMINI_URL;
        let groq = endpoint.url == GROQ_URL;
        let mut context = RequestContext {
            model: model.to_string(),
            format: endpoint.format,
            openrouter: on_openrouter && !google && !groq,
            ..base.clone()
        };
        if groq {
            context.max_tokens = GROQ_MAX_TOKENS;
        }
        // Google lets the spare read 16,000 tokens a minute: a long chat never fits.
        if groq || (model == FREE_SPARE && *chosen != model) {
            context.history_size = context.history_size.min(GROQ_HISTORY);
            let old = context.memories.len().saturating_sub(GROQ_MEMORIES);
            context.memories.drain(..old);
            context.first_memory = old;
        }
        let mut payload = context.build_payload(history, current);
        if groq {
            payload["reasoning_effort"] = json!("none");
        }
        (endpoint, payload)
    };

    let own = in_order(chosen, backups)
        .into_iter()
        .map(|model| route(Endpoint::from_config(config), model));
    // A paid or local chat model was chosen on purpose: it isn't swapped for Google's.
    let ask_gemini = !config.gemini_key.is_empty() && free;
    let gemini = GEMINI_MODELS
        .into_iter()
        .filter(|_| ask_gemini)
        .map(|model| route(Endpoint::gemini(config), model));
    let mut others: Vec<_> = gemini.collect();
    // The other two allow only 20 requests a day.
    others.sort_by_key(|(_, payload)| payload["model"] != GEMINI_MODELS[2]);
    if !config.groq_key.is_empty() && free {
        others.push(route(Endpoint::groq(config), GROQ_MODEL));
    }
    let mut routes: Vec<_> = own.chain(others).collect();
    if free && *chosen != *FREE_SPARE {
        routes.push(route(Endpoint::from_config(config), FREE_SPARE));
    }
    if free && config.private_mode && *chosen != *FREE_PRIVATE {
        routes.push(route(Endpoint::from_config(config), FREE_PRIVATE));
    }
    if free {
        routes.push(route(Endpoint::from_config(config), FREE_ROUTER));
    }
    routes
}

/// The online services a message may go to.
pub fn services(config: &Config) -> Vec<Endpoint> {
    let own = Some(Endpoint::from_config(config)).filter(|_| config.api != ApiProvider::Custom);
    let gemini = (!config.gemini_key.is_empty()).then(|| Endpoint::gemini(config));
    let groq = (!config.groq_key.is_empty()).then(|| Endpoint::groq(config));
    [own, gemini, groq].into_iter().flatten().collect()
}

/// The smallest request that shows whether `model` has room.
pub fn ping(model: &str, endpoint: &Endpoint) -> Value {
    let format = endpoint.format;
    let messages_key = match format {
        ApiFormat::Responses => "input",
        ApiFormat::ChatCompletions => "messages",
    };
    let mut ping = json!({ "model": model, format.token_key(): 16,
        messages_key: [{ "role": "user", "content": "Reply with OK." }] });
    if endpoint.private {
        privacy::protect(&endpoint.url, &mut ping);
    }
    ping
}

/// `chosen`, then the others.
fn in_order<'a>(chosen: &'a str, others: &[&'a str]) -> Vec<&'a str> {
    let others = others.iter().copied().filter(|m| *m != chosen);
    std::iter::once(chosen).chain(others).collect()
}

/// Asks for the rest of a reply that broke off after `said`.
pub fn ask_to_continue(
    payload: &mut Value,
    format: ApiFormat,
    said: &ChatEntry,
    character: Character,
) {
    let key = match format {
        ApiFormat::Responses => "input",
        ApiFormat::ChatCompletions => "messages",
    };
    if let Some(messages) = payload[key].as_array_mut() {
        messages.push(json!({ "role": "assistant", "content": response_json(said, character, Some(character)) }));
        messages.push(json!({ "role": "user", "content":
            "(The connection broke off in the middle of that reply. Carry on exactly where it \
             stopped, as if nothing had happened: the same JSON form, with only the \
             interactions that come next, up to the natural end. Repeat nothing.)" }));
    }
}

/// The payload field and value that ask `format` for structured output.
pub fn schema_field(
    format: ApiFormat,
    character: Character,
    guests: &[Character],
) -> (&'static str, Value) {
    let mut reply = reply_format(character, guests);
    match format {
        ApiFormat::Responses => ("text", json!({ "format": reply })),
        ApiFormat::ChatCompletions => {
            let schema = reply["schema"].take();
            (
                "response_format",
                json!({ "type": "json_schema", "json_schema": {
                    "name": reply["name"], "strict": reply["strict"], "schema": schema } }),
            )
        }
    }
}

/// The `text.format` that asks the API for a reply matching the prompt's JSON form
/// ("structured outputs"). Servers and models that can't do this get the same request
/// without it (see [`crate::ai::client`]); the prompt describes the form either way.
pub fn reply_format(character: Character, guests: &[Character]) -> Value {
    let profile = character.profile();
    let mut expressions = profile.expression_names();
    let mut poses = profile.pose_names();
    for guest in guests {
        // Each name once: strict schemas refuse repeats.
        for (names, more) in [
            (&mut expressions, guest.profile().expression_names()),
            (&mut poses, guest.profile().pose_names()),
        ] {
            let new: Vec<_> = more.into_iter().filter(|n| !names.contains(n)).collect();
            names.extend(new);
        }
    }
    let outfits: Vec<&str> = character.outfits().iter().map(|outfit| outfit.key).collect();
    let mut interaction = json!({
        "type": "object",
        "properties": {
            "saying": { "type": "string" },
            "expression": { "type": "string", "enum": expressions },
            "pose": { "type": "string", "enum": poses },
            "new_x": { "type": "integer", "description": "-1 to stay, or 0-100" },
            "new_scale": { "type": "integer", "description": "-1 to keep the size, or 1-10" },
        },
        "required": ["saying", "expression", "pose", "new_x", "new_scale"],
        "additionalProperties": false,
    });
    if !guests.is_empty() {
        let speakers: Vec<&str> =
            std::iter::once(&character).chain(guests).map(|c| c.name()).collect();
        interaction["properties"]["speaker"] = json!({ "type": "string", "enum": speakers });
        if let Some(required) = interaction["required"].as_array_mut() {
            required.push("speaker".into());
        }
    }
    json!({
        "type": "json_schema",
        "name": "character_reply",
        "strict": true,
        "schema": {
            "type": "object",
            "properties": {
                "interactions": { "type": "array", "items": interaction },
                "style": { "type": "string", "enum": outfits },
                "user_replies": { "type": "array", "items": { "type": "string" },
                    "description": "What the user could answer, in the user's own words" },
                "remember": { "type": "array", "items": { "type": "string" } },
                "forget": { "type": "array", "items": { "type": "integer" } },
            },
            "required": ["interactions", "style", "user_replies", "remember", "forget"],
            "additionalProperties": false,
        },
    })
}

/// A timestamp of the history (UTC) as the user's clock showed it.
fn clock(timestamp: &str) -> String {
    crate::util::local_time(timestamp).map_or_else(|| timestamp.into(), |time| time.to_string())
}

/// Re-creates the JSON the model originally produced, so past replies look like its own. The
/// user's answers are left out: models repeat old ones instead of thinking of new ones. With
/// `host`, what others said gets its `speaker` back.
fn response_json(entry: &ChatEntry, character: Character, host: Option<Character>) -> String {
    let ChatEntry::CharacterResponse {
        sayings,
        expression,
        pose,
        style,
        ..
    } = entry
    else {
        return String::new();
    };
    let sayings: Vec<String> =
        sayings.iter().flat_map(|saying| tidy_saying(saying, character)).collect();
    let guest = |saying: &str| {
        let (name, said) = saying.split_once(" says: ")?;
        let guest = Character::ALL.into_iter().find(|c| c.name() == name)?;
        Some((guest, said.to_string()))
    };
    let host = host.filter(|_| sayings.iter().any(|saying| guest(saying).is_some()));
    let interactions: Vec<Value> = sayings
        .iter()
        .map(|saying| {
            if let (Some(_), Some((guest, said))) = (host, guest(saying)) {
                // Her looks aren't kept.
                return json!({ "saying": said, "expression": "neutral", "pose": "neutral",
                    "new_x": -1, "new_scale": -1, "speaker": guest.name() });
            }
            let mut item = json!({
                "saying": saying,
                "expression": expression,
                "pose": pose,
                "new_x": -1,
                "new_scale": -1,
            });
            if let Some(host) = host {
                item["speaker"] = host.name().into();
            }
            item
        })
        .collect();
    let mut reply = json!({ "interactions": interactions });
    if !style.is_empty() {
        reply["style"] = style.as_str().into();
    }
    reply.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(history_size: u32) -> RequestContext {
        RequestContext {
            character: Character::Monika,
            preset: "default".into(),
            pronouns: "he/him".into(),
            language: "English".into(),
            model: "m".into(),
            max_tokens: 0,
            history_size,
            format: ApiFormat::Responses,
            openrouter: false,
            memories: Vec::new(),
            first_memory: 0,
            visitor: None,
            group: Vec::new(),
            recalled: Vec::new(),
            note: String::new(),
        }
    }

    #[test]
    fn chat_completions_payload() {
        let mut c = ctx(4);
        c.format = ApiFormat::of("http://localhost:1234/v1/chat/completions/");
        c.openrouter = true;
        c.model = "x/y:free".into();
        c.max_tokens = 100;
        let payload = c.build_payload(&[], &user(1));
        assert_eq!(payload["messages"].as_array().unwrap().len(), 2);
        assert!(payload.get("input").is_none());
        assert_eq!(payload["max_tokens"], 100);
        assert_eq!(payload["reasoning"]["effort"], "low");

        let (key, value) = schema_field(ApiFormat::ChatCompletions, Character::Monika, &[]);
        assert_eq!(key, "response_format");
        assert_eq!(value["json_schema"]["name"], "character_reply");
        assert!(value["json_schema"]["schema"]["properties"]["interactions"].is_object());
    }

    #[test]
    fn asks_the_models_in_order() {
        let mut config = Config {
            api_key: "or".into(),
            ..Config::default()
        };
        let models = |config: &Config| -> Vec<String> {
            let routes = routes(config, None, "", &[], &[], &user(1));
            for (endpoint, payload) in &routes {
                // Each key only ever goes to its own service, with its own fields.
                let (key, direct) = match endpoint.url.as_str() {
                    GEMINI_URL => ("g", true),
                    GROQ_URL => ("q", true),
                    _ => ("or", false),
                };
                assert_eq!(endpoint.api_key, key);
                assert_eq!(payload.get("reasoning_effort").is_some(), direct);
                assert_eq!(payload.get("reasoning").is_some(), !direct);
            }
            let model = |(_, p): &(Endpoint, Value)| p["model"].as_str().unwrap().to_string();
            routes.iter().map(model).collect()
        };
        config.private_mode = false;
        assert_eq!(models(&config), [&FREE_CHAT, &[FREE_SPARE, FREE_ROUTER][..]].concat());
        config.private_mode = true;
        let spares = [FREE_SPARE, FREE_PRIVATE, FREE_ROUTER].as_slice();
        assert_eq!(models(&config), [&FREE_CHAT, spares].concat());

        // Gemini backs up the chat.
        config.gemini_key = "g".into();
        let [best, second, roomy] = GEMINI_MODELS;
        assert_eq!(models(&config), [&FREE_CHAT, &[roomy, best, second][..], spares].concat());

        // Groq is behind Gemini, with a small prompt.
        config.groq_key = "q".into();
        assert_eq!(models(&config)[5], GROQ_MODEL);
        let facts: Vec<String> = (1..=30).map(|i| format!("Fact {i}.")).collect();
        let groq = &routes(&config, None, "", &facts, &[], &user(1))[5].1;
        assert_eq!(groq["max_tokens"], GROQ_MAX_TOKENS);
        let system = groq["messages"][0]["content"].as_str().unwrap();
        assert!(system.contains("\n30. Fact 30.") && system.contains("\n11. Fact 11."));
        assert!(!system.contains("Fact 10."));

        // So does Google's spare, which has room for little more.
        config.message_history_size = 200;
        let long: Vec<_> = (0..200).map(user).collect();
        let size = |i: usize| {
            routes(&config, None, "", &[], &long, &user(1))[i].1.to_string().len()
        };
        assert_eq!(models(&config)[6], FREE_SPARE);
        assert!(size(6) < size(0));

        // Another free model goes first; a paid one was chosen on purpose and stands alone.
        config.model = "x/y:free".into();
        assert_eq!(models(&config)[..2], ["x/y:free", FREE_CHAT[0]]);
        config.model = "openai/gpt".into();
        assert_eq!(models(&config), ["openai/gpt"]);
    }

    #[test]
    fn memories_are_numbered_in_the_prompt() {
        let mut c = ctx(4);
        c.memories = vec!["Likes tea.".into(), "Has a cat.".into()];
        let payload = c.build_payload(&[], &user(1));
        let system = payload["input"][0]["content"].as_str().unwrap();
        assert!(system.contains("Monika remembers about the user:\n1. Likes tea.\n2. Has a cat.\n"));
    }

    fn user(n: usize) -> ChatEntry {
        ChatEntry::UserAction {
            timestamp: "t".into(),
            action: format!("a{n}"),
        }
    }

    #[test]
    fn she_knows_what_time_it_is_for_the_user() {
        let at = |timestamp: &str| ChatEntry::UserAction { timestamp: timestamp.into(), action: "Hi".into() };
        let utc = "2026-12-27 13:02:59";
        let here = crate::util::local_time(utc).unwrap();
        let payload = ctx(4).build_payload(&[at(utc)], &at(utc));
        let stamp = here.format("[%Y-%m-%d %H:%M:%S] Hi").to_string();
        assert_eq!(payload["input"][1]["content"], stamp);
        let now = payload["input"][2]["content"].as_str().unwrap();
        assert!(now.starts_with(&stamp));
        assert!(now.contains(&here.format("clock says it is %A %-d %B 2026, %H:%M, ").to_string()));
    }

    #[test]
    fn splits_history_into_summary_and_turns() {
        let history: Vec<_> = (0..10).map(user).collect();
        let payload = ctx(8).build_payload(&history, &user(99));
        let input = payload["input"].as_array().unwrap();
        // system + 6 recent + current
        assert_eq!(input.len(), 8);
        let system = input[0]["content"].as_str().unwrap();
        assert!(system.contains("[t] a2\n[t] a3\n"));
        assert!(!system.contains("a1\n"));
        assert_eq!(input[6]["content"], "[t] a9");
        assert!(input[7]["content"].as_str().unwrap().starts_with("[t] a99\n(\"user_replies\""));
        assert!(payload.get("max_output_tokens").is_none());
    }

    #[test]
    fn a_long_history_moves_in_steps_and_stays_within_bounds() {
        // The older part is in the system prompt, which stays the same for a while.
        let system = |entries: usize| {
            let history: Vec<_> = (0..entries).map(user).collect();
            let payload = ctx(10_000).build_payload(&history, &user(99));
            payload["input"][0]["content"].as_str().unwrap().to_string()
        };
        assert!(system(30).contains("[t] a0\n") && system(30).contains("[t] a19\n"));
        assert!(!system(30).contains("[t] a20\n"));
        assert_eq!(system(26), system(45));
        assert_ne!(system(45), system(46));

        // Far too long: the oldest entries are left out, and the newest never.
        let long = |n: usize| ChatEntry::user_action(format!("a{n} {}", "x".repeat(5_000)));
        let history: Vec<_> = (0..100).map(long).collect();
        let text = ctx(10_000).build_payload(&history, &user(999)).to_string();
        assert!(text.len() < HISTORY_CHARS + 20_000);
        assert!(!text.contains(" a59 ") && text.contains(" a99 "));
    }

    #[test]
    fn reply_format_lists_the_characters_names() {
        let format = reply_format(Character::Monika, &[]);
        let item = &format["schema"]["properties"]["interactions"]["items"]["properties"];
        let expressions = item["expression"]["enum"].as_array().unwrap();
        assert!(expressions.contains(&json!("joyful")));
        let poses = item["pose"]["enum"].as_array().unwrap();
        assert!(poses.contains(&json!("one_hand_hip")));
    }

    #[test]
    fn a_visit_has_two_speakers() {
        let mut c = ctx(4);
        c.character = Character::Yuri;
        c.visitor = Some(Character::Natsuki);
        let payload = c.build_payload(&[], &user(1));
        let item = &payload["text"]["format"]["schema"]["properties"]["interactions"]["items"];
        assert_eq!(item["properties"]["speaker"]["enum"], json!(["Yuri", "Natsuki"]));
        assert!(item["required"].as_array().unwrap().contains(&json!("speaker")));
        let expressions = item["properties"]["expression"]["enum"].as_array().unwrap();
        assert!(expressions.contains(&json!("smartass")));
        assert_eq!(expressions.iter().filter(|e| **e == "smile").count(), 1);
        let system = payload["input"][0]["content"].as_str().unwrap();
        assert!(system.contains("Natsuki expressions: ["));
    }

    #[test]
    fn a_group_chat_has_every_speaker() {
        let mut c = ctx(4);
        c.group = vec![Character::Yuri, Character::Sayori];
        let past = ChatEntry::CharacterResponse {
            timestamp: "t".into(),
            sayings: vec!["\"Hi!\"".into(), "Yuri says: \"H-hello.\"".into()],
            expression: "joyful".into(),
            pose: "neutral".into(),
            style: "normal".into(),
            actions: vec!["Tease him".into()],
        };
        let payload = c.build_payload(std::slice::from_ref(&past), &user(1));
        let item = &payload["text"]["format"]["schema"]["properties"]["interactions"]["items"];
        assert_eq!(item["properties"]["speaker"]["enum"], json!(["Monika", "Yuri", "Sayori"]));
        let system = payload["input"][0]["content"].as_str().unwrap();
        assert!(system.contains("Yuri and Sayori from the club"));
        assert!(system.contains("\nSayori poses: ["));

        let said: Value = payload["input"][1]["content"].as_str().unwrap().parse().unwrap();
        assert_eq!(said["interactions"][0]["speaker"], "Monika");
        assert_eq!(said["interactions"][1]["speaker"], "Yuri");
        assert_eq!(said["interactions"][1]["saying"], "\"H-hello.\"");
        assert!(said.get("actions").is_none(), "old choices would be copied");

        // On her own again: nobody else is offered as a speaker.
        c.group.clear();
        let payload = c.build_payload(&[past], &user(1));
        assert!(payload.get("text").is_none());
        assert!(!payload["input"][1]["content"].as_str().unwrap().contains("speaker"));
    }

    #[test]
    fn zero_history_size_sends_no_history() {
        let history: Vec<_> = (0..4).map(user).collect();
        let payload = ctx(0).build_payload(&history, &user(9));
        assert_eq!(payload["input"].as_array().unwrap().len(), 2);
    }
}
