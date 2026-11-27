use dioxus::prelude::*;

use crate::api;
use crate::model::{
    anchor_day, average_per_day, day_span, entered_label, format_day, format_input_kwh, format_kwh,
    format_saved, format_span, gap_label, local_date, next_meter_on_day, parse_cutoff, parse_meter,
    parse_people, period_containing, previous_meter_on_day, reading_span_days, reports, summarize,
    today,
    validate_reading_day, ReadingEdit, ReadingInput, SettingsInput,
};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Log,
    History,
    Report,
    Setup,
}

#[derive(Clone, PartialEq)]
struct Notice {
    ok: bool,
    text: String,
}

#[derive(Clone, Copy)]
struct AppCtx {
    data: Signal<Option<crate::model::Snapshot>>,
    load_error: Signal<Option<String>>,
    banner: Signal<Option<Notice>>,
    tab: Signal<Tab>,
    busy: Signal<bool>,
    editing: Signal<Option<i64>>,
    confirm_delete: Signal<bool>,
    meter_input: Signal<String>,
    people_input: Signal<String>,
    day_input: Signal<String>,
    cutoff_input: Signal<String>,
    baseline_input: Signal<String>,
    baseline_on_input: Signal<String>,
    setup_seeded: Signal<bool>,
    dark: Signal<bool>,
    theme_ready: Signal<bool>,
    report_on: Signal<Option<String>>,
    loader: Resource<std::result::Result<crate::model::Snapshot, String>>,
}

#[component]
pub fn Shell() -> Element {
    let ctx = AppCtx {
        data: use_signal(|| None),
        load_error: use_signal(|| None),
        banner: use_signal(|| None),
        tab: use_signal(|| Tab::Log),
        busy: use_signal(|| false),
        editing: use_signal(|| None),
        confirm_delete: use_signal(|| false),
        meter_input: use_signal(String::new),
        people_input: use_signal(|| "1".to_string()),
        day_input: use_signal(|| today().to_string()),
        cutoff_input: use_signal(String::new),
        baseline_input: use_signal(String::new),
        baseline_on_input: use_signal(String::new),
        setup_seeded: use_signal(|| false),
        dark: use_signal(|| false),
        theme_ready: use_signal(|| false),
        report_on: use_signal(|| None),
        loader: use_resource(|| async { api::load_snapshot().await }),
    };
    use_context_provider(|| ctx);

    use_effect(move || {
        let mut dark = ctx.dark;
        let mut theme_ready = ctx.theme_ready;
        spawn(async move {
            let stored = document::eval(r#"return localStorage.getItem("meralco-dark") === "1";"#)
                .await
                .ok()
                .and_then(|value| value.as_bool())
                .unwrap_or(false);
            dark.set(stored);
            theme_ready.set(true);
        });
    });

    use_effect(move || {
        let enabled = ctx.dark.cloned();
        let ready = ctx.theme_ready.cloned();
        let on = if enabled { "true" } else { "false" };
        let color = if enabled { "#1c1712" } else { "#f6f1e8" };
        let store = if ready {
            let flag = if enabled { "1" } else { "0" };
            format!(r#"localStorage.setItem("meralco-dark", "{flag}");"#)
        } else {
            String::new()
        };
        let _ = document::eval(&format!(
            r#"document.documentElement.classList.toggle("dark", {on});
               {store}
               const meta = document.querySelector('meta[name="theme-color"]');
               if (meta) meta.setAttribute("content", "{color}");"#
        ));
    });

    use_effect(move || {
        let mut ctx = ctx;
        if ctx.data.cloned().is_some() {
            return;
        }
        match ctx.loader.cloned() {
            Some(Ok(snap)) => {
                ctx.load_error.set(None);
                ctx.data.set(Some(snap));
            }
            Some(Err(err)) => ctx.load_error.set(Some(err)),
            None => {}
        }
    });

    use_effect(move || {
        let mut ctx = ctx;
        if ctx.setup_seeded.cloned() {
            return;
        }
        let Some(snap) = ctx.data.cloned() else {
            return;
        };
        let Some(settings) = snap.settings else {
            return;
        };
        ctx.cutoff_input.set(settings.cutoff_day.to_string());
        ctx.baseline_input
            .set(format_input_kwh(settings.baseline_kwh));
        ctx.baseline_on_input.set(settings.baseline_on);
        ctx.setup_seeded.set(true);
    });

    use_effect(move || {
        let mut ctx = ctx;
        let Some(id) = ctx.editing.cloned() else {
            return;
        };
        let missing = ctx
            .data
            .cloned()
            .map(|snap| !snap.readings.iter().any(|reading| reading.id == id))
            .unwrap_or(false);
        if missing {
            ctx.editing.set(None);
            ctx.confirm_delete.set(false);
        }
    });

    let ready = ctx.data.cloned().is_some();
    let failed = ctx.load_error.cloned();

    rsx! {
        div { class: if ctx.dark.cloned() { "app dark" } else { "app" },
            Header {}
            main {
                if let Some(err) = failed {
                    if !ready {
                        section { class: "card",
                            h2 { "The log did not open" }
                            p { class: "lede", "{err}" }
                            button {
                                class: "primary",
                                r#type: "button",
                                onclick: move |_| {
                                    let mut ctx = ctx;
                                    ctx.load_error.set(None);
                                    ctx.loader.restart();
                                },
                                "Try again"
                            }
                        }
                    }
                }
                if !ready && ctx.load_error.cloned().is_none() {
                    section { class: "card loading",
                        p { "Opening the meter log…" }
                    }
                }
                if ready {
                    Banner {}
                    match ctx.tab.cloned() {
                        Tab::Log => rsx! { LogPanel {} },
                        Tab::History => rsx! { HistoryPanel {} },
                        Tab::Report => rsx! { ReportPanel {} },
                        Tab::Setup => rsx! { SetupPanel {} },
                    }
                }
            }
            if ready {
                Nav {}
            }
        }
    }
}

#[component]
fn Header() -> Element {
    let ctx = use_context::<AppCtx>();
    let dark = ctx.dark.cloned();
    rsx! {
        header { class: "top",
            div { class: "brand",
                span { class: "bolt", aria_hidden: "true",
                    svg {
                        view_box: "0 0 24 24",
                        path {
                            d: "M13 2 4 14h7l-1 8 9-12h-7l1-8z",
                            fill: "currentColor",
                        }
                    }
                }
                div {
                    p { class: "eyebrow", "Household meter" }
                    h1 { "Meralco Tracker" }
                }
            }
            button {
                class: "theme",
                r#type: "button",
                aria_pressed: if dark { "true" } else { "false" },
                onclick: move |_| {
                    let mut ctx = ctx;
                    ctx.dark.set(!ctx.dark.cloned());
                },
                "Dark"
                span { class: if dark { "switch on" } else { "switch" }, aria_hidden: "true" }
            }
        }
    }
}

#[component]
fn Banner() -> Element {
    let ctx = use_context::<AppCtx>();
    let Some(notice) = ctx.banner.cloned() else {
        return rsx! {};
    };
    let class = if notice.ok { "banner ok" } else { "banner err" };
    rsx! {
        p { class, role: "status", "{notice.text}" }
    }
}

#[component]
fn Nav() -> Element {
    let ctx = use_context::<AppCtx>();
    rsx! {
        nav { class: "tabs",
            button {
                r#type: "button",
                class: if ctx.tab.cloned() == Tab::Log { "tab active" } else { "tab" },
                onclick: move |_| open_tab(ctx, Tab::Log),
                "Log"
            }
            button {
                r#type: "button",
                class: if ctx.tab.cloned() == Tab::History { "tab active" } else { "tab" },
                onclick: move |_| open_tab(ctx, Tab::History),
                "History"
            }
            button {
                r#type: "button",
                class: if ctx.tab.cloned() == Tab::Report { "tab active" } else { "tab" },
                onclick: move |_| open_tab(ctx, Tab::Report),
                "Report"
            }
            button {
                r#type: "button",
                class: if ctx.tab.cloned() == Tab::Setup { "tab active" } else { "tab" },
                onclick: move |_| open_tab(ctx, Tab::Setup),
                "Setup"
            }
        }
    }
}

#[component]
fn LogPanel() -> Element {
    let ctx = use_context::<AppCtx>();
    let Some(snap) = ctx.data.cloned() else {
        return rsx! {};
    };
    let Some(settings) = snap.settings.clone() else {
        return rsx! {
            section { class: "card",
                h2 { "Start from the last bill" }
                p { class: "lede",
                    "Set the day Meralco reads the meter, and the reading on the bill from before this app. After that, each visit is the number on the meter and how many people were home."
                }
                button {
                    class: "primary",
                    r#type: "button",
                    onclick: move |_| open_tab(ctx, Tab::Setup),
                    "Set cutoff and previous reading"
                }
            }
        };
    };

    let summary = summarize(&settings, &snap.readings, today());
    let editing_id = ctx
        .editing
        .cloned()
        .filter(|id| snap.readings.iter().any(|reading| reading.id == *id));
    let editing = editing_id.and_then(|id| {
        snap.readings
            .iter()
            .find(|reading| reading.id == id)
            .cloned()
    });
    let chosen_day =
        validate_reading_day(&ctx.day_input.cloned(), today(), &settings.baseline_on).ok();
    let previous = chosen_day
        .map(|day| previous_meter_on_day(&settings, &snap.readings, day, editing.as_ref()))
        .unwrap_or(settings.baseline_kwh);
    let upcoming =
        chosen_day.and_then(|day| next_meter_on_day(&snap.readings, day, editing.as_ref()));
    let preview = parse_meter(&ctx.meter_input.cloned())
        .ok()
        .map(|meter| meter - previous);
    let span_days = chosen_day.and_then(|day| {
        anchor_day(&settings, &snap.readings, day, editing.as_ref())
            .and_then(|start| day_span(start, day))
    });
    let preview_text = preview.map(|delta| {
        if delta < -0.000_1 {
            (
                true,
                format!(
                    "That is {} kWh, which is lower than the previous meter.",
                    format_kwh(delta)
                ),
            )
        } else if let Some(days) = span_days.filter(|days| *days > 1) {
            let average = average_per_day(delta, days).unwrap_or(delta);
            (
                false,
                format!(
                    "{} kWh since the previous reading, {} kWh / day across {days} days.",
                    format_kwh(delta),
                    format_kwh(average)
                ),
            )
        } else {
            (
                false,
                format!("{} kWh since the previous reading.", format_kwh(delta)),
            )
        }
    });

    rsx! {
        section { class: "period",
            p { class: "eyebrow", "This bill period" }
            h2 { "{format_day(summary.start)} – {format_day(summary.end)}" }
            p { class: "period-total",
                span { class: "figure", "{format_kwh(summary.total_kwh)}" }
                span { " kWh so far" }
            }
            p { class: "meta",
                "Next cutoff {format_day(summary.next_cutoff)}. "
                if summary.readings_in_period == 0 {
                    "No readings saved in this window yet."
                } else if summary.readings_in_period == 1 {
                    "1 reading saved in this window."
                } else {
                    "{summary.readings_in_period} readings saved in this window."
                }
            }
        }

        section { class: "card",
            if let Some(reading) = editing {
                h2 { "Correct this reading" }
                p { class: "hint",
                    "Entered {format_saved(reading.saved_at)}. Changing the number or the day keeps that entered time."
                }
                if let Some(updated) = reading.updated_at {
                    p { class: "hint", "Last corrected {format_saved(updated)}." }
                }
            } else {
                h2 { "Log a reading" }
                p { class: "hint",
                    "The day defaults to today. Pick an earlier day if you missed one. The time you press save is still recorded."
                }
            }

            label {
                span { "Reading day" }
                input {
                    r#type: "date",
                    min: "{settings.baseline_on}",
                    max: "{today()}",
                    value: "{ctx.day_input}",
                    disabled: ctx.busy.cloned(),
                    oninput: move |event| {
                        let mut ctx = ctx;
                        ctx.day_input.set(event.value());
                    },
                }
            }
            p { class: "hint", "Use a previous day to catch up. It is filed on that day, before any later readings." }

            label {
                span { "Meter reading (kWh)" }
                input {
                    r#type: "text",
                    inputmode: "decimal",
                    autocomplete: "off",
                    placeholder: "10000",
                    value: "{ctx.meter_input}",
                    disabled: ctx.busy.cloned(),
                    oninput: move |event| {
                        let mut ctx = ctx;
                        ctx.meter_input.set(event.value());
                    },
                    onkeydown: move |event| {
                        if event.key() == Key::Enter {
                            save_reading(ctx);
                        }
                    },
                }
            }
            p { class: "hint", "Previous meter: {format_kwh(previous)} kWh. Enter the meter, not the amount used." }
            if let Some(next) = upcoming {
                p { class: "hint", "The next saved reading is {format_kwh(next)} kWh, so this one has to stay at or below that." }
            }
            if let Some((warn, text)) = preview_text {
                p { class: if warn { "preview warn" } else { "preview" }, "{text}" }
            }

            label {
                span { "People home that day" }
                input {
                    r#type: "number",
                    inputmode: "numeric",
                    min: "0",
                    max: "100",
                    step: "1",
                    value: "{ctx.people_input}",
                    disabled: ctx.busy.cloned(),
                    oninput: move |event| {
                        let mut ctx = ctx;
                        ctx.people_input.set(event.value());
                    },
                }
            }

            div { class: "actions",
                button {
                    class: "primary",
                    r#type: "button",
                    disabled: ctx.busy.cloned(),
                    onclick: move |_| save_reading(ctx),
                    if editing_id.is_some() { "Save correction" } else { "Save reading" }
                }
                if editing_id.is_some() {
                    button {
                        class: "ghost",
                        r#type: "button",
                        disabled: ctx.busy.cloned(),
                        onclick: move |_| cancel_edit(ctx),
                        "Cancel"
                    }
                }
            }

            if editing_id.is_some() {
                if ctx.confirm_delete.cloned() {
                    div { class: "confirm",
                        p { "Remove this saved reading?" }
                        div { class: "actions",
                            button {
                                class: "danger",
                                r#type: "button",
                                disabled: ctx.busy.cloned(),
                                onclick: move |_| delete_reading(ctx),
                                "Remove"
                            }
                            button {
                                class: "ghost",
                                r#type: "button",
                                disabled: ctx.busy.cloned(),
                                onclick: move |_| {
                                    let mut ctx = ctx;
                                    ctx.confirm_delete.set(false);
                                },
                                "Keep"
                            }
                        }
                    }
                } else {
                    button {
                        class: "text danger-text",
                        r#type: "button",
                        disabled: ctx.busy.cloned(),
                        onclick: move |_| {
                            let mut ctx = ctx;
                            ctx.confirm_delete.set(true);
                        },
                        "Remove this entry"
                    }
                }
            }
        }
    }
}

#[component]
fn HistoryPanel() -> Element {
    let ctx = use_context::<AppCtx>();
    let Some(snap) = ctx.data.cloned() else {
        return rsx! {};
    };
    let Some(settings) = snap.settings.clone() else {
        return rsx! {
            p { class: "empty", "Set the cutoff and previous billing reading first." }
        };
    };
    let groups = crate::model::group_latest_first(&settings, &snap.readings);

    rsx! {
        section { class: "card flat",
            h2 { "Saved readings" }
            p { class: "hint",
                "Each entry keeps the meter, when you saved it, the kWh since the previous reading, and how many people were home. A gap of more than one day is split into an average per day."
            }
        }
        if groups.is_empty() {
            p { class: "empty", "No readings yet. Log the meter when you look at it." }
        }
        for group in groups {
            section { class: "day", key: "{group.day}",
                h3 { "{format_day(group.day)}" }
                for row in group.rows {
                    article { class: "entry", key: "{row.reading.id}",
                        div { class: "entry-top",
                            p { class: "when", "{entered_label(group.day, row.reading.saved_at)}" }
                            button {
                                class: "text",
                                r#type: "button",
                                onclick: {
                                    let id = row.reading.id;
                                    move |_| begin_edit(ctx, id)
                                },
                                "Correct"
                            }
                        }
                        p { class: "meter", "{format_kwh(row.reading.meter_kwh)} kWh" }
                        p { class: if row.consumed_kwh < -0.000_1 { "delta down" } else { "delta" },
                            "{signed_kwh(row.consumed_kwh)} kWh · {people_label(row.reading.people)}"
                            if row.reading.people > 0 {
                                " · {format_kwh(row.consumed_kwh / row.reading.people as f64)} kWh / person"
                            }
                        }
                        p { class: "hint",
                            "{gap_label(row.previous_at, row.reading.recorded_at, &settings.baseline_on)}"
                        }
                        if let Some(days) = reading_span_days(
                            row.previous_at,
                            row.reading.recorded_at,
                            &settings.baseline_on,
                        ) {
                            if days > 1 {
                                if let Some(average) = average_per_day(row.consumed_kwh, days) {
                                    p { class: "hint",
                                        "{format_kwh(average)} kWh / day across {days} days."
                                    }
                                }
                            }
                        }
                        if let Some(updated) = row.reading.updated_at {
                            p { class: "hint edited", "Corrected {format_saved(updated)}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ReportPanel() -> Element {
    let ctx = use_context::<AppCtx>();
    let Some(snap) = ctx.data.cloned() else {
        return rsx! {};
    };
    let Some(settings) = snap.settings.clone() else {
        return rsx! {
            p { class: "empty", "Set the cutoff and previous billing reading first." }
        };
    };
    let periods = reports(&settings, &snap.readings, today());
    let picked = ctx.report_on.cloned();
    let selected = periods
        .iter()
        .find(|period| Some(period.start.to_string()) == picked)
        .cloned()
        .unwrap_or_else(|| periods[0].clone());
    let detail = if selected.rows.is_empty() {
        "This cutoff starts at 0 kWh. It fills in as you log the meter. Months you already saved stay in this list.".to_string()
    } else if selected.current {
        format!(
            "Opened at {} kWh. Latest reading {} kWh.",
            format_kwh(selected.anchor_kwh),
            format_kwh(selected.latest_kwh.unwrap_or(selected.anchor_kwh))
        )
    } else {
        format!(
            "Opened at {} kWh and closed at {} kWh.",
            format_kwh(selected.anchor_kwh),
            format_kwh(selected.latest_kwh.unwrap_or(selected.anchor_kwh))
        )
    };
    let rows: Vec<_> = selected.rows.iter().rev().cloned().collect();

    rsx! {
        section { class: "period",
            p { class: "eyebrow",
                if selected.current { "This month" } else { "Saved month" }
            }
            h2 { "{format_span(selected.start, selected.end)}" }
            p { class: "period-total",
                span { class: "figure", "{format_kwh(selected.total_kwh)}" }
                span {
                    if selected.current { " kWh so far" } else { " kWh" }
                }
            }
            p { class: "meta", "{detail}" }
        }

        section { class: "card flat",
            h2 { "Months" }
            p { class: "hint",
                "A new cutoff starts the next month at 0 kWh. Open any month below to see the readings saved in it."
            }
            div { class: "months",
                for period in periods {
                    button {
                        r#type: "button",
                        key: "{period.start}",
                        class: if period.start == selected.start { "month active" } else { "month" },
                        onclick: {
                            let start = period.start.to_string();
                            move |_| {
                                let mut ctx = ctx;
                                ctx.report_on.set(Some(start.clone()));
                            }
                        },
                        span { "{format_span(period.start, period.end)}" }
                        span { class: "month-kwh",
                            "{format_kwh(period.total_kwh)} kWh"
                            if period.current { " · now" }
                        }
                    }
                }
            }
        }

        if rows.is_empty() {
            p { class: "empty", "No readings saved in this month yet." }
        }
        for row in rows {
            article { class: "entry", key: "{row.reading.id}",
                div { class: "entry-top",
                    p { class: "when",
                        "{format_day(local_date(row.reading.recorded_at))} · {entered_label(local_date(row.reading.recorded_at), row.reading.saved_at)}"
                    }
                    button {
                        class: "text",
                        r#type: "button",
                        onclick: {
                            let id = row.reading.id;
                            move |_| begin_edit(ctx, id)
                        },
                        "Correct"
                    }
                }
                p { class: "meter", "{format_kwh(row.reading.meter_kwh)} kWh" }
                p { class: if row.consumed_kwh < -0.000_1 { "delta down" } else { "delta" },
                    "{signed_kwh(row.consumed_kwh)} kWh · {people_label(row.reading.people)}"
                }
                if let Some(days) = reading_span_days(
                    row.previous_at,
                    row.reading.recorded_at,
                    &settings.baseline_on,
                ) {
                    if days > 1 {
                        if let Some(average) = average_per_day(row.consumed_kwh, days) {
                            p { class: "hint",
                                "{format_kwh(average)} kWh / day across {days} days."
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn SetupPanel() -> Element {
    let ctx = use_context::<AppCtx>();
    let Some(snap) = ctx.data.cloned() else {
        return rsx! {};
    };
    let window = parse_cutoff(&ctx.cutoff_input.cloned()).ok().map(|day| {
        let (start, end, next) = period_containing(day, today());
        (start, end, next)
    });

    rsx! {
        section { class: "card",
            h2 { "Cutoff and previous bill" }
            p { class: "lede",
                "Cutoff is the day each month when Meralco reads the meter and the bill period starts. The previous reading is the meter number on the last bill, from before this log."
            }

            label {
                span { "Cutoff day" }
                input {
                    r#type: "number",
                    inputmode: "numeric",
                    min: "1",
                    max: "31",
                    step: "1",
                    placeholder: "15",
                    value: "{ctx.cutoff_input}",
                    disabled: ctx.busy.cloned(),
                    oninput: move |event| {
                        let mut ctx = ctx;
                        ctx.cutoff_input.set(event.value());
                    },
                }
            }
            p { class: "hint", "Use 1–28 if you want the same date every month. 29, 30, and 31 use the last day in shorter months." }
            if let Some((start, end, next)) = window {
                p { class: "preview",
                    "Current window: {format_day(start)} – {format_day(end)}. Next cutoff {format_day(next)}."
                }
            }

            label {
                span { "Previous billing reading (kWh)" }
                input {
                    r#type: "text",
                    inputmode: "decimal",
                    autocomplete: "off",
                    placeholder: "10000",
                    value: "{ctx.baseline_input}",
                    disabled: ctx.busy.cloned(),
                    oninput: move |event| {
                        let mut ctx = ctx;
                        ctx.baseline_input.set(event.value());
                    },
                }
            }
            label {
                span { "Date of that reading" }
                input {
                    r#type: "date",
                    max: "{today()}",
                    value: "{ctx.baseline_on_input}",
                    disabled: ctx.busy.cloned(),
                    oninput: move |event| {
                        let mut ctx = ctx;
                        ctx.baseline_on_input.set(event.value());
                    },
                }
            }

            button {
                class: "primary",
                r#type: "button",
                disabled: ctx.busy.cloned(),
                onclick: move |_| save_setup(ctx),
                if snap.settings.is_some() { "Update setup" } else { "Save setup" }
            }
            p { class: "storage", "{snap.storage_note}" }
        }
    }
}

fn open_tab(mut ctx: AppCtx, tab: Tab) {
    ctx.tab.set(tab);
    ctx.banner.set(None);
}

fn cancel_edit(mut ctx: AppCtx) {
    ctx.editing.set(None);
    ctx.confirm_delete.set(false);
    ctx.meter_input.set(String::new());
    ctx.day_input.set(today().to_string());
    ctx.banner.set(None);
}

fn begin_edit(mut ctx: AppCtx, id: i64) {
    let Some(snap) = ctx.data.cloned() else {
        return;
    };
    let Some(reading) = snap.readings.iter().find(|reading| reading.id == id) else {
        return;
    };
    ctx.meter_input.set(format_input_kwh(reading.meter_kwh));
    ctx.people_input.set(reading.people.to_string());
    ctx.day_input
        .set(local_date(reading.recorded_at).to_string());
    ctx.editing.set(Some(id));
    ctx.confirm_delete.set(false);
    ctx.banner.set(None);
    ctx.tab.set(Tab::Log);
}

fn save_reading(mut ctx: AppCtx) {
    if ctx.busy.cloned() {
        return;
    }
    let meter = match parse_meter(&ctx.meter_input.cloned()) {
        Ok(meter) => meter,
        Err(err) => {
            notify(ctx, false, err);
            return;
        }
    };
    let people = match parse_people(&ctx.people_input.cloned()) {
        Ok(people) => people,
        Err(err) => {
            notify(ctx, false, err);
            return;
        }
    };
    let baseline_on = ctx
        .data
        .cloned()
        .and_then(|snap| snap.settings.map(|settings| settings.baseline_on))
        .unwrap_or_default();
    let day = match validate_reading_day(&ctx.day_input.cloned(), today(), &baseline_on) {
        Ok(day) => day,
        Err(err) => {
            notify(ctx, false, err);
            return;
        }
    };
    let reading_on = day.to_string();
    let editing = ctx.editing.cloned();
    ctx.busy.set(true);
    ctx.banner.set(None);
    spawn(async move {
        let mut ctx = ctx;
        let result = if let Some(id) = editing {
            api::update_reading(ReadingEdit {
                id,
                meter_kwh: meter,
                people,
                reading_on: reading_on.clone(),
            })
            .await
        } else {
            api::add_reading(ReadingInput {
                meter_kwh: meter,
                people,
                reading_on: reading_on.clone(),
            })
            .await
        };
        ctx.busy.set(false);
        match result {
            Ok(snap) => {
                ctx.data.set(Some(snap));
                ctx.meter_input.set(String::new());
                ctx.day_input.set(today().to_string());
                ctx.confirm_delete.set(false);
                if editing.is_some() {
                    ctx.editing.set(None);
                    ctx.tab.set(Tab::History);
                    notify(ctx, true, "Reading corrected.".into());
                } else {
                    notify(ctx, true, format!("Reading saved for {}.", format_day(day)));
                }
            }
            Err(err) => notify(ctx, false, err),
        }
    });
}

fn delete_reading(mut ctx: AppCtx) {
    if ctx.busy.cloned() {
        return;
    }
    let Some(id) = ctx.editing.cloned() else {
        return;
    };
    ctx.busy.set(true);
    ctx.banner.set(None);
    spawn(async move {
        let mut ctx = ctx;
        let result = api::delete_reading(id).await;
        ctx.busy.set(false);
        match result {
            Ok(snap) => {
                ctx.data.set(Some(snap));
                ctx.editing.set(None);
                ctx.confirm_delete.set(false);
                ctx.meter_input.set(String::new());
                ctx.day_input.set(today().to_string());
                ctx.tab.set(Tab::History);
                notify(ctx, true, "Reading removed.".into());
            }
            Err(err) => notify(ctx, false, err),
        }
    });
}

fn save_setup(mut ctx: AppCtx) {
    if ctx.busy.cloned() {
        return;
    }
    let cutoff_day = match parse_cutoff(&ctx.cutoff_input.cloned()) {
        Ok(day) => day,
        Err(err) => {
            notify(ctx, false, err);
            return;
        }
    };
    let baseline_kwh = match parse_meter(&ctx.baseline_input.cloned()) {
        Ok(meter) => meter,
        Err(err) => {
            notify(ctx, false, err);
            return;
        }
    };
    let baseline_on = ctx.baseline_on_input.cloned();
    if crate::model::parse_date(&baseline_on).is_err() {
        notify(ctx, false, "Enter the date on the previous bill.".into());
        return;
    }
    let was_first = ctx.data.cloned().and_then(|snap| snap.settings).is_none();
    ctx.busy.set(true);
    ctx.banner.set(None);
    spawn(async move {
        let mut ctx = ctx;
        let result = api::save_settings(SettingsInput {
            cutoff_day,
            baseline_kwh,
            baseline_on,
        })
        .await;
        ctx.busy.set(false);
        match result {
            Ok(snap) => {
                if let Some(settings) = &snap.settings {
                    ctx.cutoff_input.set(settings.cutoff_day.to_string());
                    ctx.baseline_input
                        .set(format_input_kwh(settings.baseline_kwh));
                    ctx.baseline_on_input.set(settings.baseline_on.clone());
                }
                ctx.data.set(Some(snap));
                ctx.setup_seeded.set(true);
                if was_first {
                    ctx.tab.set(Tab::Log);
                }
                notify(ctx, true, "Setup saved.".into());
            }
            Err(err) => notify(ctx, false, err),
        }
    });
}

fn notify(mut ctx: AppCtx, ok: bool, text: String) {
    ctx.banner.set(Some(Notice { ok, text }));
}

fn people_label(people: i64) -> String {
    match people {
        0 => "nobody home".into(),
        1 => "1 person".into(),
        count => format!("{count} people"),
    }
}

fn signed_kwh(value: f64) -> String {
    if value > 0.000_1 {
        format!("+{}", format_kwh(value))
    } else {
        format_kwh(value)
    }
}
