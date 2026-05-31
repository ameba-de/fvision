use std::env;

use fvision::prelude::*;

fn env_value(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| "<unset>".to_string())
}

fn main() {
    let detection = TerminalDetection::from_environment();
    let profile_override = env::var("FVISION_TERMINAL_PROFILE").ok();
    let parsed_profile = TerminalProfileOverride::from_raw(profile_override.clone());
    let auto_host = AutoHostDriver::detection();
    let detection_plan = TerminalSessionPlan::from_capabilities(detection.capabilities);
    let auto_host_plan = auto_host.session_plan();

    println!("Environment");
    println!("  TERM: {}", env_value("TERM"));
    println!("  COLORTERM: {}", env_value("COLORTERM"));
    println!("  LC_ALL: {}", env_value("LC_ALL"));
    println!("  LC_CTYPE: {}", env_value("LC_CTYPE"));
    println!("  LANG: {}", env_value("LANG"));
    println!("  TERMINFO: {}", env_value("TERMINFO"));
    println!("  TERMINFO_DIRS: {}", env_value("TERMINFO_DIRS"));
    println!(
        "  FVISION_TERMINAL_PROFILE: {}",
        profile_override.as_deref().unwrap_or("<unset>")
    );
    println!("  parsed override status: {parsed_profile:?}");
    println!();

    println!("Auto Host");
    println!("  kind: {:?}", auto_host.kind);
    println!("  terminal detected: {}", auto_host.terminal.is_some());
    println!("  capabilities: {:#?}", auto_host.capabilities());
    println!();

    println!("Terminal Detection");
    println!("  term: {:?}", detection.term);
    println!("  color_term: {:?}", detection.color_term);
    println!("  locale: {:?}", detection.locale);
    println!("  kind: {:?}", detection.kind);
    println!("  capability_source: {:?}", detection.capability_source);
    println!("  terminfo_available: {}", detection.terminfo_available);
    println!(
        "  profile_override_raw: {:?}",
        detection.profile_override_raw
    );
    println!(
        "  profile_override_status: {:?}",
        detection.profile_override_status
    );
    println!("  profile_override: {:?}", detection.profile_override);
    println!("  capabilities: {:#?}", detection.capabilities);
    println!();

    println!("Default Emitted Session Plan");
    println!("  terminal input enter: {:?}", detection_plan.input_enter);
    println!("  terminal input exit: {:?}", detection_plan.input_exit);
    println!("  terminal output enter: {:?}", detection_plan.output_enter);
    println!("  terminal output exit: {:?}", detection_plan.output_exit);
    println!("  auto host: {auto_host_plan:#?}");
}
