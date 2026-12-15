//! Character animation script command table and parser.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamType {
    None,
    String,
    Int,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandDef {
    pub index: usize,
    pub name: &'static str,
    pub param: ParamType,
}

impl CommandDef {
    pub const fn new(index: usize, name: &'static str, param: ParamType) -> Self {
        Self { index, name, param }
    }
}

// Mirrors ScriptCommandParser.command in the game's CharlieWin script namespace.
// All 120 entries are non-null in the source table.
static COMMANDS: [CommandDef; 120] = [
    CommandDef::new(0, "joyjump", ParamType::None),
    CommandDef::new(1, "setanim", ParamType::String),
    CommandDef::new(2, "gotoframe", ParamType::Int),
    CommandDef::new(3, "setjump", ParamType::Int),
    CommandDef::new(4, "slide", ParamType::Int),
    CommandDef::new(5, "backup", ParamType::Int),
    CommandDef::new(6, "setatkgoto", ParamType::Int),
    CommandDef::new(7, "setlowergoto", ParamType::Int),
    CommandDef::new(8, "setuppergoto", ParamType::Int),
    CommandDef::new(9, "cleargotos", ParamType::None),
    CommandDef::new(10, "float", ParamType::None),
    CommandDef::new(11, "killme", ParamType::None),
    CommandDef::new(12, "ethereal", ParamType::None),
    CommandDef::new(13, "solid", ParamType::None),
    CommandDef::new(14, "setstronggoto", ParamType::Int),
    CommandDef::new(15, "quake", ParamType::Int),
    CommandDef::new(16, "runjump", ParamType::None),
    CommandDef::new(17, "charge", ParamType::Int),
    CommandDef::new(18, "unfloat", ParamType::None),
    CommandDef::new(19, "ifupgoto", ParamType::Int),
    CommandDef::new(20, "ifdowngoto", ParamType::Int),
    CommandDef::new(21, "rollburn", ParamType::None),
    CommandDef::new(22, "dodgeburn", ParamType::None),
    CommandDef::new(23, "jumpburn", ParamType::None),
    CommandDef::new(24, "showgrabber", ParamType::String),
    CommandDef::new(25, "openchest", ParamType::None),
    CommandDef::new(26, "ladderup", ParamType::None),
    CommandDef::new(27, "ladderdown", ParamType::None),
    CommandDef::new(28, "ladderoffup", ParamType::None),
    CommandDef::new(29, "ladderoffdown", ParamType::None),
    CommandDef::new(30, "onladderdown", ParamType::None),
    CommandDef::new(31, "play", ParamType::String),
    CommandDef::new(32, "sndmove", ParamType::None),
    CommandDef::new(33, "setfall", ParamType::Int),
    CommandDef::new(34, "useitem", ParamType::None),
    CommandDef::new(35, "startchant", ParamType::None),
    CommandDef::new(36, "firechant", ParamType::None),
    CommandDef::new(37, "activateswitch", ParamType::None),
    CommandDef::new(38, "voxjab", ParamType::None),
    CommandDef::new(39, "voxfierce", ParamType::None),
    CommandDef::new(40, "voxhit", ParamType::None),
    CommandDef::new(41, "voxdie", ParamType::None),
    CommandDef::new(42, "voxlaugh", ParamType::None),
    CommandDef::new(43, "voxgrowl", ParamType::None),
    CommandDef::new(44, "voxscream", ParamType::None),
    CommandDef::new(45, "readmessage", ParamType::None),
    CommandDef::new(46, "hidebottle", ParamType::None),
    CommandDef::new(47, "setbuff", ParamType::None),
    CommandDef::new(48, "resetswipes", ParamType::None),
    CommandDef::new(49, "setitemgoto", ParamType::Int),
    CommandDef::new(50, "warp", ParamType::None),
    CommandDef::new(51, "startwarp", ParamType::None),
    CommandDef::new(52, "sorcer", ParamType::None),
    CommandDef::new(53, "setrelgoto", ParamType::Int),
    CommandDef::new(54, "leap", ParamType::None),
    CommandDef::new(55, "aimon", ParamType::None),
    CommandDef::new(56, "aimoff", ParamType::None),
    CommandDef::new(57, "setstrongonlygoto", ParamType::Int),
    CommandDef::new(58, "groundslide", ParamType::Int),
    CommandDef::new(59, "upsidedown", ParamType::None),
    CommandDef::new(60, "setatkonlygoto", ParamType::Int),
    CommandDef::new(61, "setupperonlygoto", ParamType::Int),
    CommandDef::new(62, "rollatk", ParamType::None),
    CommandDef::new(63, "selfbuff", ParamType::None),
    CommandDef::new(64, "ifbuffedgoto", ParamType::Int),
    CommandDef::new(65, "kickriposte", ParamType::None),
    CommandDef::new(66, "ifr25goto", ParamType::Int),
    CommandDef::new(67, "ifr50goto", ParamType::Int),
    CommandDef::new(68, "ifr75goto", ParamType::Int),
    CommandDef::new(69, "setoffgoto", ParamType::Int),
    CommandDef::new(70, "atkcharge", ParamType::None),
    CommandDef::new(71, "strongcharge", ParamType::None),
    CommandDef::new(72, "ifdownedgoto", ParamType::Int),
    CommandDef::new(73, "canstomp", ParamType::None),
    CommandDef::new(74, "cantstomp", ParamType::None),
    CommandDef::new(75, "swordwarp", ParamType::None),
    CommandDef::new(76, "starthang", ParamType::None),
    CommandDef::new(77, "endhang", ParamType::None),
    CommandDef::new(78, "lightcandle", ParamType::None),
    CommandDef::new(79, "ifnotunnelgoto", ParamType::Int),
    CommandDef::new(80, "killdialog", ParamType::None),
    CommandDef::new(81, "gotooff", ParamType::None),
    CommandDef::new(82, "switchtoghost", ParamType::None),
    CommandDef::new(83, "iftargbelowgoto", ParamType::Int),
    CommandDef::new(84, "aircombo", ParamType::None),
    CommandDef::new(85, "iflivinggoto", ParamType::Int),
    CommandDef::new(86, "dmggrabber", ParamType::Int),
    CommandDef::new(87, "setstronglightgoto", ParamType::Int),
    CommandDef::new(88, "cantturn", ParamType::None),
    CommandDef::new(89, "canturn", ParamType::None),
    CommandDef::new(90, "frictionoff", ParamType::None),
    CommandDef::new(91, "frictionon", ParamType::None),
    CommandDef::new(92, "capestep", ParamType::None),
    CommandDef::new(93, "minicapestep", ParamType::None),
    CommandDef::new(94, "poisongrabber", ParamType::Int),
    CommandDef::new(95, "blastgrabber", ParamType::String),
    CommandDef::new(96, "cloakwarp", ParamType::None),
    CommandDef::new(97, "startcloakwarp", ParamType::None),
    CommandDef::new(98, "sndspellcharge", ParamType::None),
    CommandDef::new(99, "setloweronlygoto", ParamType::Int),
    CommandDef::new(100, "ifphasegoto", ParamType::Int),
    CommandDef::new(101, "facetarg", ParamType::None),
    CommandDef::new(102, "setmashthreshgoto", ParamType::Int),
    CommandDef::new(103, "zoombump", ParamType::Int),
    CommandDef::new(104, "resethitswipe", ParamType::None),
    CommandDef::new(105, "weapslide", ParamType::Int),
    CommandDef::new(106, "canroll", ParamType::None),
    CommandDef::new(107, "ifcrazegoto", ParamType::Int),
    CommandDef::new(108, "setstronguppergoto", ParamType::Int),
    CommandDef::new(109, "setstronglowergoto", ParamType::Int),
    CommandDef::new(110, "dropgrabber", ParamType::String),
    CommandDef::new(111, "setjampgoto", ParamType::Int),
    CommandDef::new(112, "skelewarp", ParamType::None),
    CommandDef::new(113, "impale", ParamType::None),
    CommandDef::new(114, "exebarge", ParamType::None),
    CommandDef::new(115, "crushin", ParamType::None),
    CommandDef::new(116, "hidehelm", ParamType::None),
    CommandDef::new(117, "forcehelmhair", ParamType::None),
    CommandDef::new(118, "forcehelmbeard", ParamType::None),
    CommandDef::new(119, "forcenameless", ParamType::None),
];

/// All commands in original index order.
pub fn commands() -> &'static [CommandDef] {
    &COMMANDS
}

/// Commands sorted case-insensitively by name for UI pickers.
pub fn sorted_commands() -> Vec<&'static CommandDef> {
    let mut list: Vec<&'static CommandDef> = COMMANDS.iter().collect();
    list.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.index.cmp(&b.index))
    });
    list
}

/// Exact lookup after trimming surrounding whitespace.
pub fn lookup(name: &str) -> Option<&'static CommandDef> {
    let name = name.trim();
    COMMANDS.iter().find(|def| def.name == name)
}

/// Split raw script text into command name and trimmed parameter text.
fn raw_split(script: &str) -> (&str, &str) {
    let trimmed = script.trim();
    if trimmed.is_empty() {
        return ("", "");
    }
    match trimmed.find(char::is_whitespace) {
        Some(pos) => (&trimmed[..pos], trimmed[pos..].trim()),
        None => (trimmed, ""),
    }
}

/// Split script text into command name and parameter text.
/// Known commands with no parameter drop any trailing text; unknown commands keep it.
pub fn split_script(script: &str) -> (String, String) {
    let (name, param) = raw_split(script);
    if matches!(lookup(name), Some(def) if def.param == ParamType::None) {
        return (name.to_string(), String::new());
    }
    (name.to_string(), param.to_string())
}

/// Format a script line. Empty parameters are omitted, and None commands never take one.
pub fn format_script(name: &str, param: &str) -> String {
    let name = name.trim();
    let param = param.trim();
    if param.is_empty() || matches!(lookup(name), Some(def) if def.param == ParamType::None) {
        name.to_string()
    } else {
        format!("{name} {param}")
    }
}

/// Parse a known command and its trimmed parameter text.
pub fn parse_script(script: &str) -> Option<(&'static CommandDef, String)> {
    let (name, param) = split_script(script);
    let def = lookup(&name)?;
    Some((def, param))
}

/// Validate a script line against the command table.
pub fn validate_script(script: &str) -> Result<(), String> {
    let (name, param) = raw_split(script);
    if name.is_empty() {
        return Err("script is empty".to_string());
    }
    let Some(def) = lookup(name) else {
        return Err(format!("unknown command: {name}"));
    };
    match def.param {
        ParamType::None => {
            if !param.is_empty() {
                return Err(format!("{} takes no parameter", def.name));
            }
        }
        ParamType::String => {
            if param.is_empty() {
                return Err(format!("{} requires a string parameter", def.name));
            }
        }
        ParamType::Int => {
            if param.is_empty() {
                return Err(format!("{} requires an integer parameter", def.name));
            }
            if param.parse::<i32>().is_err() {
                return Err(format!(
                    "{} requires an integer parameter, got '{}'",
                    def.name, param
                ));
            }
        }
    }
    Ok(())
}

/// Build a valid placeholder script for UI insertion.
pub fn default_script(name: &str) -> String {
    let name = name.trim();
    match lookup(name).map(|def| def.param) {
        Some(ParamType::Int) => format!("{name} 0"),
        Some(ParamType::String) => format!("{name} value"),
        Some(ParamType::None) | None => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn table_has_all_commands() {
        let cmds = commands();
        assert_eq!(cmds.len(), 120);
        assert_eq!(
            cmds.iter().map(|def| def.index).collect::<Vec<_>>(),
            (0..120).collect::<Vec<_>>()
        );
        let unique: HashSet<&str> = cmds.iter().map(|def| def.name).collect();
        assert_eq!(unique.len(), cmds.len());
    }

    #[test]
    fn default_scripts_round_trip() {
        for def in commands() {
            let script = default_script(def.name);
            if let Err(error) = validate_script(&script) {
                panic!("default script '{}' failed validation: {}", script, error);
            }
            let (parsed, param) = parse_script(&script).expect("default script should parse");
            assert_eq!(parsed.index, def.index);
            assert_eq!(parsed.name, def.name);
            assert_eq!(parsed.param, def.param);
            assert_eq!(format_script(parsed.name, &param), script);
        }
    }

    #[test]
    fn default_script_values() {
        assert_eq!(default_script("cleargotos"), "cleargotos");
        assert_eq!(default_script("gotoframe"), "gotoframe 0");
        assert_eq!(default_script("setanim"), "setanim value");
    }

    #[test]
    fn split_and_unknown_commands() {
        assert_eq!(
            split_script("  setanim   attack swing  "),
            ("setanim".to_string(), "attack swing".to_string())
        );
        assert_eq!(
            split_script("cleargotos"),
            ("cleargotos".to_string(), String::new())
        );
        assert_eq!(
            split_script("cleargotos extra"),
            ("cleargotos".to_string(), String::new())
        );
        assert_eq!(
            split_script("bogus   arg text "),
            ("bogus".to_string(), "arg text".to_string())
        );
        assert_eq!(split_script("   "), (String::new(), String::new()));
        assert_eq!(split_script("bogus"), ("bogus".to_string(), String::new()));

        assert!(lookup("  setanim\n").is_some());
        assert!(lookup("bogus").is_none());
        assert!(parse_script("bogus arg").is_none());
        let error = validate_script("bogus arg").unwrap_err();
        assert!(error.contains("bogus"));
    }

    #[test]
    fn rejects_invalid_scripts() {
        assert!(validate_script("").is_err());
        assert!(validate_script("   ").is_err());

        assert!(validate_script("gotoframe").is_err());
        assert!(validate_script("gotoframe abc").is_err());
        assert!(validate_script("gotoframe 1.5").is_err());
        assert!(validate_script("gotoframe 999999999999").is_err());
        assert!(validate_script("gotoframe -12").is_ok());

        assert!(validate_script("setanim").is_err());
        assert!(validate_script("setanim   ").is_err());
        assert!(validate_script("setanim idle").is_ok());

        assert!(validate_script("cleargotos x").is_err());
        assert!(validate_script("cleargotos").is_ok());
    }

    #[test]
    fn parses_known_commands() {
        let (def, param) = parse_script("setanim attack_swing").unwrap();
        assert_eq!(def.index, 1);
        assert_eq!(def.name, "setanim");
        assert_eq!(def.param, ParamType::String);
        assert_eq!(param, "attack_swing");

        let (def, param) = parse_script("gotoframe 42").unwrap();
        assert_eq!(def.index, 2);
        assert_eq!(def.name, "gotoframe");
        assert_eq!(def.param, ParamType::Int);
        assert_eq!(param, "42");

        let (def, param) = parse_script("cleargotos").unwrap();
        assert_eq!(def.index, 9);
        assert_eq!(def.name, "cleargotos");
        assert_eq!(def.param, ParamType::None);
        assert_eq!(param, "");
    }

    #[test]
    fn formats_scripts() {
        assert_eq!(format_script("cleargotos", ""), "cleargotos");
        assert_eq!(format_script("cleargotos", "x"), "cleargotos");
        assert_eq!(format_script("gotoframe", ""), "gotoframe");
        assert_eq!(format_script("gotoframe", " 5 "), "gotoframe 5");
        assert_eq!(format_script("setanim", "idle"), "setanim idle");
        assert_eq!(format_script("unknown", "x"), "unknown x");
        assert_eq!(format_script("unknown", ""), "unknown");
    }

    #[test]
    fn sorted_order_is_case_insensitive() {
        let sorted = sorted_commands();
        assert_eq!(sorted.len(), commands().len());
        for pair in sorted.windows(2) {
            assert!(
                pair[0].name.to_ascii_lowercase() <= pair[1].name.to_ascii_lowercase(),
                "{} should sort before {}",
                pair[0].name,
                pair[1].name
            );
        }
        let indices: HashSet<usize> = sorted.iter().map(|def| def.index).collect();
        assert_eq!(indices.len(), commands().len());
    }
}
