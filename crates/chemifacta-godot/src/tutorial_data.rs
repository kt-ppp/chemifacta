//! TUT1: the tutorial definitions of `data/tutorial/*.toml`, embedded at build
//! time, checked and handed to Godot as JSON (Godot has no TOML reader). Only
//! keys of the text catalog are here; the display is `tutorial_manager.gd`.

use godot::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const SCREENS: &str = include_str!("../../../data/tutorial/screens.toml");
const FIRST: &str = include_str!("../../../data/tutorial/first.toml");
const SCREEN_TUTORIALS: &str = include_str!("../../../data/tutorial/screen_tutorials.toml");

/// Named game-state conditions `tutorial_manager.gd` evaluates.
const CHECKS: [&str; 18] = [
    "research_requested",
    "research_finished",
    "notebook_record",
    "has_record",
    "survey_requested",
    "survey_received",
    "forest_site",
    "works_built",
    "day_advanced",
    "wood_sold",
    // TUT3 (docs/design/ph3i-materials-and-tut3.md 3): what was chosen.
    "bench_source_sample",
    "bench_destination_empty",
    "bench_observe_drafted",
    "bench_transfer_drafted",
    "works_kind_logging_camp",
    "great_work_chosen",
    "routes_material_page",
    "routes_route_chosen",
];
/// The advisor's groups, in the design's order.
const GROUPS: [&str; 6] = ["lab", "notebook", "works", "map", "market", "screen"];

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Screen {
    id: String,
    scene: Vec<String>,
    #[serde(default)]
    visible: String,
    #[serde(default)]
    hidden: Vec<String>,
    #[serde(default)]
    openers: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Task {
    text: String,
    done: String,
    #[serde(default)]
    target: String,
}

/// TUT3: a condition that has to go on holding while the step is up; when it
/// stops, the tutorial goes back to the step `back` (which chooses it again).
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Keep {
    check: String,
    back: usize,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Step {
    kind: String,
    title: String,
    /// A task card may do without one.
    #[serde(default)]
    body: String,
    #[serde(default)]
    target: String,
    #[serde(default)]
    advance: String,
    /// TUT2: a bubble also goes on when one of these buttons is pressed
    /// (node names as in `target`, "A|B" being both, not the first shown).
    #[serde(default)]
    press: String,
    /// TUT3: the press only moves the step on if this `check:` holds then (the
    /// text asks for one thing to be chosen, not any).
    #[serde(default)]
    expect: String,
    /// TUT3: kept true while the step is up, else back to a choosing step.
    #[serde(default)]
    keep: Vec<Keep>,
    /// TUT3: on entering the step (not a replay) go to this screen.
    #[serde(default)]
    open_screen: String,
    /// Absent: the tutorial's screen. Empty: any screen.
    screen: Option<String>,
    /// While `needs` is not shown, `via` is framed instead of the target.
    #[serde(default)]
    needs: String,
    #[serde(default)]
    via: String,
    #[serde(default, rename(deserialize = "task"))]
    tasks: Vec<Task>,
    /// PH1d: a center card with a choice: `accept` (opening the screen
    /// `accept_screen`) or `decline`; both go on.
    #[serde(default)]
    accept: String,
    #[serde(default)]
    accept_screen: String,
    #[serde(default)]
    decline: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Tutorial {
    id: String,
    list: String,
    group: String,
    title: String,
    #[serde(default)]
    screen: String,
    #[serde(default)]
    dot: String,
    #[serde(default)]
    available: String,
    /// Offered only while this is shown on its screen.
    #[serde(default)]
    shows: String,
    #[serde(rename(deserialize = "step"))]
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScreenFile {
    screen: Vec<Screen>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TutorialFile {
    tutorial: Vec<Tutorial>,
}

#[derive(Serialize)]
struct Definitions {
    screens: Vec<Screen>,
    tutorials: Vec<Tutorial>,
}

fn check(condition: bool, message: impl FnOnce() -> String) -> Result<(), String> {
    if condition { Ok(()) } else { Err(message()) }
}

fn condition(text: &str, screens: &BTreeSet<&str>) -> bool {
    match text.split_once(':') {
        Some(("screen", id)) => screens.contains(id),
        Some(("check", name)) => CHECKS.contains(&name),
        Some(_) => false,
        None => [
            "next",
            "press",
            "seen",
            "camera_rotate",
            "camera_zoom",
            "camera_pan",
        ]
        .contains(&text),
    }
}

fn key(text: &str) -> bool {
    text.starts_with("tutorial.")
}

fn load(screens: &str, tutorials: &[&str]) -> Result<Definitions, String> {
    let screens = toml::from_str::<ScreenFile>(screens)
        .map_err(|e| e.to_string())?
        .screen;
    let mut all = Vec::new();
    for text in tutorials {
        all.extend(
            toml::from_str::<TutorialFile>(text)
                .map_err(|e| e.to_string())?
                .tutorial,
        );
    }
    let ids: BTreeSet<&str> = screens.iter().map(|s| s.id.as_str()).collect();
    check(ids.len() == screens.len(), || "duplicate screen id".into())?;
    let mut seen = BTreeSet::new();
    for t in &all {
        let at = &t.id;
        check(seen.insert(at.as_str()), || format!("{at}: duplicate id"))?;
        // "advisor": read in the advisor only; it never starts by itself.
        check(
            ["first", "screen", "advisor"].contains(&t.list.as_str()),
            || format!("{at}: unknown list"),
        )?;
        check(GROUPS.contains(&t.group.as_str()), || {
            format!("{at}: unknown group")
        })?;
        check(key(&t.title), || format!("{at}: title is not a key"))?;
        check(
            t.screen.is_empty() || ids.contains(t.screen.as_str()),
            || format!("{at}: unknown screen"),
        )?;
        // A screen tutorial starts when its screen is opened.
        check(t.list != "screen" || !t.screen.is_empty(), || {
            format!("{at}: a screen tutorial needs a screen")
        })?;
        check(
            t.available.is_empty()
                || (t.available.starts_with("check:") && condition(&t.available, &ids)),
            || format!("{at}: unknown availability"),
        )?;
        check(!t.steps.is_empty(), || format!("{at}: no steps"))?;
        for (index, step) in t.steps.iter().enumerate() {
            let bodyless = step.kind == "task" && step.body.is_empty();
            check(key(&step.title) && (bodyless || key(&step.body)), || {
                format!("{at}: step text is not a key")
            })?;
            let choice = [&step.accept, &step.accept_screen, &step.decline];
            check(
                choice.iter().all(|c| c.is_empty())
                    || (step.kind == "center"
                        && key(&step.accept)
                        && key(&step.decline)
                        && ids.contains(step.accept_screen.as_str())),
                || format!("{at}: a choice is a center card with two keys and a screen"),
            )?;
            check(step.needs.is_empty() == step.via.is_empty(), || {
                format!("{at}: needs and via go together")
            })?;
            check(
                step.screen
                    .as_deref()
                    .is_none_or(|s| s.is_empty() || ids.contains(s)),
                || format!("{at}: unknown step screen"),
            )?;
            match step.kind.as_str() {
                "bubble" => check(!step.target.is_empty(), || {
                    format!("{at}: a bubble needs a target")
                })?,
                "center" => check(step.advance == "next", || {
                    format!("{at}: a center card advances with next")
                })?,
                "task" => check(!step.tasks.is_empty() && step.advance.is_empty(), || {
                    format!("{at}: a task card needs tasks and no advance")
                })?,
                _ => return Err(format!("{at}: unknown step kind")),
            }
            check(step.press.is_empty() || step.kind == "bubble", || {
                format!("{at}: only a bubble goes on at a press")
            })?;
            check(
                step.expect.is_empty()
                    || ((step.advance == "press" || !step.press.is_empty())
                        && step.expect.starts_with("check:")
                        && condition(&step.expect, &ids)),
                || format!("{at}: an expect is a known check on a step that goes on at a press"),
            )?;
            for keep in &step.keep {
                check(
                    step.kind == "bubble"
                        && keep.back < index
                        && keep.check.starts_with("check:")
                        && condition(&keep.check, &ids),
                    || format!("{at}: a keep is a known check on a bubble, going back to an earlier step"),
                )?;
            }
            check(
                step.open_screen.is_empty() || ids.contains(step.open_screen.as_str()),
                || format!("{at}: unknown open_screen"),
            )?;
            if step.kind != "task" {
                check(step.tasks.is_empty(), || {
                    format!("{at}: tasks outside a task card")
                })?;
                check(
                    step.advance != "seen" && condition(&step.advance, &ids),
                    || format!("{at}: unknown advance"),
                )?;
            }
            for task in &step.tasks {
                check(key(&task.text), || format!("{at}: task text is not a key"))?;
                check(task.done != "next" && condition(&task.done, &ids), || {
                    format!("{at}: unknown task condition")
                })?;
                let pointed = matches!(task.done.as_str(), "press" | "seen");
                check(!pointed || !task.target.is_empty(), || {
                    format!("{at}: a press or seen task needs a target")
                })?;
            }
        }
    }
    Ok(Definitions {
        screens,
        tutorials: all,
    })
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct TutorialData {}

#[godot_api]
impl TutorialData {
    /// `{"screens": […], "tutorials": […]}`, or `{"error": "…"}`.
    #[func]
    fn json(&self) -> GString {
        let text = load(SCREENS, &[FIRST, SCREEN_TUTORIALS])
            .and_then(|d| serde_json::to_string(&d).map_err(|e| e.to_string()))
            .unwrap_or_else(|e| serde_json::json!({ "error": e }).to_string());
        GString::from(text.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_tutorials_are_valid() {
        let data = load(SCREENS, &[FIRST, SCREEN_TUTORIALS]).unwrap();
        let first: Vec<&str> = data
            .tutorials
            .iter()
            .filter(|t| t.list == "first")
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(
            first,
            [
                "first_camera",
                "first_lab",
                "first_experiment",
                "first_records",
                "first_split",
                "first_survey",
                "first_build",
                "first_warehouse",
                "first_ledger",
                "first_orders",
                "first_planet",
            ]
        );
        assert_eq!(data.tutorials.len() - first.len(), 30);
        // TUT3: the steps that ask for one thing check that it was chosen.
        let steps = |id: &str| {
            &data
                .tutorials
                .iter()
                .find(|t| t.id == id)
                .unwrap()
                .steps
        };
        let split = steps("first_split");
        assert_eq!(split[0].expect, "check:bench_source_sample");
        assert_eq!(split[1].expect, "check:bench_destination_empty");
        assert_eq!(split[2].expect, "check:bench_transfer_drafted");
        assert_eq!(split[1].keep.len(), 1);
        assert_eq!(split[2].keep[1].back, 1);
        assert_eq!(
            steps("first_experiment")[1].expect,
            "check:bench_observe_drafted"
        );
        let build = steps("first_build");
        assert_eq!(build[1].expect, "check:works_kind_logging_camp");
        assert_eq!(build[2].keep[1].back, 1);
        let json = serde_json::to_value(&data).unwrap();
        assert_eq!(
            json["tutorials"][0]["steps"][1]["tasks"][0]["done"],
            "camera_pan"
        );
    }

    #[test]
    fn unknown_references_are_refused() {
        let tutorial = |step: &str| {
            format!(
                "[[tutorial]]\nid = \"a\"\nlist = \"first\"\ngroup = \"lab\"\n\
                 title = \"tutorial.a\"\n[[tutorial.step]]\ntitle = \"tutorial.a\"\n\
                 body = \"tutorial.a\"\n{step}\n"
            )
        };
        for step in [
            "kind = \"bubble\"\nadvance = \"press\"",
            "kind = \"bubble\"\ntarget = \"B\"\nadvance = \"screen:nowhere\"",
            "kind = \"bubble\"\ntarget = \"B\"\nadvance = \"check:nothing\"",
            "kind = \"center\"\nadvance = \"press\"",
            "kind = \"center\"\nadvance = \"next\"\npress = \"B\"",
            "kind = \"task\"",
            "kind = \"bubble\"\ntarget = \"B\"\nadvance = \"press\"\nneeds = \"C\"",
            "kind = \"task\"\n[[tutorial.step.task]]\ntext = \"tutorial.a\"\ndone = \"seen\"",
            "kind = \"bubble\"\ntarget = \"B\"\nadvance = \"press\"\nexpect = \"check:nothing\"",
            "kind = \"bubble\"\ntarget = \"B\"\nadvance = \"next\"\nexpect = \"check:bench_source_sample\"",
            "kind = \"bubble\"\ntarget = \"B\"\nadvance = \"press\"\n[[tutorial.step.keep]]\ncheck = \"check:bench_source_sample\"\nback = 0",
            "kind = \"bubble\"\ntarget = \"B\"\nadvance = \"press\"\nopen_screen = \"nowhere\"",
        ] {
            assert!(load(SCREENS, &[&tutorial(step)]).is_err(), "{step}");
        }
        let fine = tutorial("kind = \"center\"\nadvance = \"next\"");
        assert!(load(SCREENS, &[&fine]).is_ok());
        assert!(load(SCREENS, &[&fine, &fine]).is_err(), "duplicate id");
    }
}
