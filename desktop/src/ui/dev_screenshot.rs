use std::time::Duration;

use gpui_kit::{AsyncWindowContext, WeakEntity};

use crate::state::app_state::ViewMode;
use crate::ui::root::StynxWindow;

const STEP_SEPARATOR: char = ';';
const DEFAULT_STEPS: &str = "chat;code";

pub fn start(this: WeakEntity<StynxWindow>, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    let Ok(dir) = std::env::var("STYNX_SCREENSHOT_DIR") else { return };
    let steps = std::env::var("STYNX_SCREENSHOT_STEPS").unwrap_or_else(|_| DEFAULT_STEPS.into());
    let steps: Vec<String> = steps.split(STEP_SEPARATOR).map(str::to_string).collect();
    window
        .spawn(cx, async move |cx: &mut AsyncWindowContext| {
            cx.background_executor().timer(Duration::from_secs(6)).await;
            for step in steps {
                let _ = this.update_in(cx, |root, window, cx| root.run_dev_step(&step, window, cx));
                cx.background_executor().timer(Duration::from_millis(1500)).await;
                let path = format!("{dir}/{step}.png");
                let _ = cx.update(|window, _| match window.render_to_image() {
                    Ok(image) => {
                        let _ = image.save(&path);
                    }
                    Err(error) => eprintln!("screenshot {path}: {error}"),
                });
            }
            let _ = cx.update(|_, cx| cx.quit());
        })
        .detach();
}

pub fn parse_machine(machine: &str) -> crate::state::remote::MachineChoice {
    match machine {
        "local" => crate::state::remote::MachineChoice::Local,
        alias => crate::state::remote::MachineChoice::Remote(alias.to_string()),
    }
}

pub fn parse_choice(step: &str) -> Option<stynx_agent::permission::PromptChoice> {
    match step {
        "allow" => Some(stynx_agent::permission::PromptChoice::AllowOnce),
        "deny" => Some(stynx_agent::permission::PromptChoice::Deny),
        _ => None,
    }
}

pub fn parse_view_mode(step: &str) -> Option<ViewMode> {
    match step {
        "chat" => Some(ViewMode::Chat),
        "code" => Some(ViewMode::Code),
        _ => None,
    }
}
