use std::fmt;

/// Error returned when a deep link value is invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeepLinkError {
    /// Value is empty.
    Empty,
    /// Value is longer than 64 characters.
    TooLong,
    /// Value contains unsupported characters.
    InvalidCharacter(char),
    /// Value contains an unsupported admin permission name.
    InvalidPermission(String),
    /// Bot/app name is invalid.
    InvalidName,
}

impl fmt::Display for DeepLinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("deep link value is empty"),
            Self::TooLong => f.write_str("deep link value is longer than 64 characters"),
            Self::InvalidCharacter(ch) => {
                write!(f, "deep link value contains invalid character: {ch:?}")
            }
            Self::InvalidPermission(name) => {
                write!(f, "deep link admin permission is invalid: {name}")
            }
            Self::InvalidName => f.write_str("deep link bot/app name is invalid"),
        }
    }
}

impl std::error::Error for DeepLinkError {}

/// Validates a Telegram deep link parameter (`A-Z`, `a-z`, `0-9`, `_`, `-`, max 64 chars).
pub fn validate_param(param: &str) -> Result<(), DeepLinkError> {
    if param.is_empty() {
        return Err(DeepLinkError::Empty);
    }
    if param.len() > 64 {
        return Err(DeepLinkError::TooLong);
    }
    if let Some(ch) = param
        .chars()
        .find(|ch| !(ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-'))
    {
        return Err(DeepLinkError::InvalidCharacter(ch));
    }
    Ok(())
}

/// Validates a Telegram bot username component.
pub fn validate_bot_username(name: &str) -> Result<(), DeepLinkError> {
    validate_name_component(name, 5)
}

/// Validates a Telegram mini app short name component.
pub fn validate_app_name(name: &str) -> Result<(), DeepLinkError> {
    validate_name_component(name, 1)
}

/// Validates a Telegram username/app short name component.
pub fn validate_name(name: &str) -> Result<(), DeepLinkError> {
    // Backward-compatible: bot usernames require min length 5.
    validate_bot_username(name)
}

fn validate_name_component(name: &str, min_len: usize) -> Result<(), DeepLinkError> {
    if name.is_empty() {
        return Err(DeepLinkError::Empty);
    }
    if name.len() < min_len || name.len() > 32 {
        return Err(DeepLinkError::InvalidName);
    }
    if let Some(ch) = name
        .chars()
        .find(|ch| !(ch.is_ascii_alphanumeric() || *ch == '_'))
    {
        return Err(DeepLinkError::InvalidCharacter(ch));
    }
    Ok(())
}

fn validate_permissions(permissions: &str) -> Result<(), DeepLinkError> {
    if permissions.is_empty() {
        return Ok(());
    }
    const ALLOWED: &[&str] = &[
        "change_info",
        "post_messages",
        "edit_messages",
        "delete_messages",
        "restrict_members",
        "invite_users",
        "pin_messages",
        "manage_topics",
        "promote_members",
        "manage_video_chats",
        "anonymous",
        "manage_chat",
        "post_stories",
        "edit_stories",
        "delete_stories",
        "manage_direct_messages",
        "manage_tags",
    ];
    for name in permissions.split('+') {
        if name.is_empty() || !ALLOWED.contains(&name) {
            return Err(DeepLinkError::InvalidPermission(name.to_string()));
        }
    }
    Ok(())
}

/// Extracts the parameter from a `/start` command.
///
/// Works with `/start <param>` and `/start@bot <param>`.
/// Returns `None` when there is no parameter.
///
/// ```
/// use surfgram_deeplink::start_param;
///
/// assert_eq!(start_param("/start ref_42"), Some("ref_42"));
/// assert_eq!(start_param("/start@mybot ref_42"), Some("ref_42"));
/// assert_eq!(start_param("/start"), None);
/// ```
pub fn start_param(text: &str) -> Option<&str> {
    let text = text.trim();
    let (cmd, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    if cmd == "/start" || cmd.starts_with("/start@") {
        return Some(rest);
    }
    None
}

/// Builder for `https://t.me/...` deep links.
///
/// ```
/// use surfgram_deeplink::DeepLink;
///
/// let link = DeepLink::bot("mybot").start("ref_42").unwrap();
/// assert_eq!(link, "https://t.me/mybot?start=ref_42");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeepLink {
    bot: String,
}

impl DeepLink {
    /// Creates a builder for a bot username (without `@`).
    pub fn bot(username: impl Into<String>) -> Self {
        let username = username.into();
        let username = username.strip_prefix('@').unwrap_or(&username).to_string();
        Self { bot: username }
    }

    fn bot_name(&self) -> Result<&str, DeepLinkError> {
        validate_bot_username(&self.bot)?;
        Ok(&self.bot)
    }

    /// `https://t.me/<bot>?start=<param>`
    pub fn start(&self, param: &str) -> Result<String, DeepLinkError> {
        validate_param(param)?;
        Ok(format!("https://t.me/{}?start={param}", self.bot_name()?))
    }

    /// `https://t.me/<bot>?startgroup=<param>`
    pub fn start_group(&self, param: &str) -> Result<String, DeepLinkError> {
        validate_param(param)?;
        Ok(format!(
            "https://t.me/{}?startgroup={param}",
            self.bot_name()?
        ))
    }

    /// `https://t.me/<bot>?startgroup&admin=<permissions>`
    ///
    /// Pass an empty string for no admin permissions.
    pub fn start_group_admin(&self, permissions: &str) -> Result<String, DeepLinkError> {
        let permissions = permissions.trim();
        validate_permissions(permissions)?;
        let bot = self.bot_name()?;
        if permissions.is_empty() {
            Ok(format!("https://t.me/{bot}?startgroup"))
        } else {
            Ok(format!("https://t.me/{bot}?startgroup&admin={permissions}"))
        }
    }

    /// `https://t.me/<bot>?startapp=<param>`
    pub fn start_app(&self, param: &str) -> Result<String, DeepLinkError> {
        validate_param(param)?;
        Ok(format!(
            "https://t.me/{}?startapp={param}",
            self.bot_name()?
        ))
    }

    /// `https://t.me/<bot>/<app>?startapp=<param>`
    pub fn start_app_link(&self, app: &str, param: &str) -> Result<String, DeepLinkError> {
        validate_app_name(app)?;
        validate_param(param)?;
        Ok(format!(
            "https://t.me/{}/{}?startapp={param}",
            self.bot_name()?,
            app
        ))
    }
}
