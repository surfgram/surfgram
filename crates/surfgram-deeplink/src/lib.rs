use std::fmt;

/// Error returned when a deep link parameter is invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeepLinkError {
    /// Parameter is empty.
    Empty,
    /// Parameter is longer than 64 characters.
    TooLong,
    /// Parameter contains unsupported characters.
    InvalidCharacter(char),
}

impl fmt::Display for DeepLinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("deep link parameter is empty"),
            Self::TooLong => f.write_str("deep link parameter is longer than 64 characters"),
            Self::InvalidCharacter(ch) => {
                write!(f, "deep link parameter contains invalid character: {ch:?}")
            }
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

    /// `https://t.me/<bot>?start=<param>`
    pub fn start(&self, param: &str) -> Result<String, DeepLinkError> {
        validate_param(param)?;
        Ok(format!("https://t.me/{}?start={param}", self.bot))
    }

    /// `https://t.me/<bot>?startgroup=<param>`
    pub fn start_group(&self, param: &str) -> Result<String, DeepLinkError> {
        validate_param(param)?;
        Ok(format!("https://t.me/{}?startgroup={param}", self.bot))
    }

    /// `https://t.me/<bot>?startgroup&admin=<permissions>`
    ///
    /// Pass an empty string for no admin permissions.
    pub fn start_group_admin(&self, permissions: &str) -> String {
        let permissions = permissions.trim();
        if permissions.is_empty() {
            format!("https://t.me/{}?startgroup", self.bot)
        } else {
            format!("https://t.me/{}?startgroup&admin={permissions}", self.bot)
        }
    }

    /// `https://t.me/<bot>?startapp=<param>`
    pub fn start_app(&self, param: &str) -> Result<String, DeepLinkError> {
        validate_param(param)?;
        Ok(format!("https://t.me/{}?startapp={param}", self.bot))
    }

    /// `https://t.me/<bot>/<app>?startapp=<param>`
    pub fn start_app_link(&self, app: &str, param: &str) -> Result<String, DeepLinkError> {
        validate_param(param)?;
        Ok(format!(
            "https://t.me/{}/{}?startapp={param}",
            self.bot, app
        ))
    }
}
