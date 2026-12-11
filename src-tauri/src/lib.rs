mod background;
mod clock;
mod backup;
mod commands;
mod db;
#[cfg(test)]
mod dash_guard;
mod error;
mod grading;
mod materials;
mod models;
mod notifier;
mod overview;
mod numbering;
mod prompts;
mod schedule;
mod search;
mod submit_undo;
mod theme;
mod topic;
mod tray;
mod terms;
mod archive;
mod semester;

use commands::{assignments, deadlines, grading as grade, materials as mats, schedule as sched, settings, subjects};
use std::sync::Mutex;
use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;

pub fn run() {
    let app = tauri::Builder::default()
        // Must be registered first: a second launch just reveals the running instance.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| background::show_main(app)))
        .plugin(tauri_plugin_log::Builder::new().level(log::LevelFilter::Info).build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(background::autostart_arg())))
        .on_window_event(background::on_window_event)
        // The window is shown once the page is there, already in the right theme: no flash.
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Finished {
                background::show_on_start(webview.app_handle());
            }
        })
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            // a confirmed restore is applied here, while nothing has the database open
            let _ = std::fs::remove_dir_all(dir.join(backup::STAGING));
            let restore = backup::swap::apply_pending(&dir);
            if restore == backup::swap::Outcome::Stuck {
                return Err("an interrupted restore could not be undone; the data is in restore-old".into());
            }
            app.manage(commands::backup::BackupState::new(restore));
            let conn = db::open(&dir.join("kpi-hub.db"))?;
            if let Err(e) = numbering::fix_auto_numbers_once(&conn) {
                log::error!("renumbering works failed: {e}");
            }
            if let Err(e) = topic::clean_repeated_topics_once(&conn) {
                log::error!("cleaning repeated topics failed: {e}");
            }
            let pref = commands::settings::get_theme_db(&conn).unwrap_or_else(|_| "system".into());
            app.manage(db::Db(Mutex::new(conn)));
            app.manage(submit_undo::SubmitUndo::default());
            theme::apply(app.handle(), &pref);

            tray::create(app.handle())?;
            background::init_autostart_default(app.handle());
            // fallback: show the window even if the page never reports that it loaded
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                background::show_on_start(&handle);
            });
            notifier::start(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::about::app_info,
            commands::search::search,
            commands::share::share_export,
            commands::share::share_save_file,
            commands::share::share_pick_file,
            commands::share::share_parse,
            commands::share::share_changes,
            commands::share::share_apply,
            commands::share::share_candidates,
            commands::share::share_export_many,
            commands::share::share_save_many_file,
            commands::share::share_bundle_matches,
            commands::share::share_bundle_changes,
            commands::share::share_bundle_apply,
            commands::terms::current_term,
            commands::terms::archive_terms,
            commands::terms::archive_subjects,
            commands::terms::restore_subject,
            commands::terms::semester_proposal,
            commands::terms::start_semester,
            commands::terms::decline_semester,
            commands::backup::backup_status,
            commands::backup::create_backup,
            commands::backup::pick_restore,
            commands::backup::cancel_restore,
            commands::backup::apply_restore,
            commands::backup::take_restore_result,
            background::get_autostart,
            background::set_autostart,
            settings::get_theme,
            settings::set_theme,
            settings::get_profile,
            settings::set_profile,
            settings::get_notification_settings,
            settings::set_notification_settings,
            settings::get_tour_state,
            settings::set_tour_state,
            subjects::list_subjects,
            subjects::get_subject,
            subjects::create_subject,
            subjects::update_subject,
            subjects::delete_subject,
            assignments::list_assignments,
            assignments::create_assignment,
            assignments::update_assignment,
            assignments::set_assignment_status,
            assignments::open_submit_undo,
            assignments::undo_submit,
            assignments::next_work_number,
            assignments::delete_assignment,
            deadlines::list_deadlines,
            deadlines::list_tasks,
            deadlines::create_deadline,
            deadlines::update_deadline,
            deadlines::set_deadline_done,
            deadlines::delete_deadline,
            sched::save_groups,
            sched::simulation_data,
            sched::groups_count,
            sched::search_groups,
            sched::find_group,
            sched::save_schedule,
            sched::export_calendar,
            sched::group_change_preview,
            sched::change_group,
            sched::get_schedule,
            sched::get_now_next,
            sched::get_day_plan,
            sched::get_occurrences,
            sched::set_current_week,
            sched::set_lesson_override,
            sched::bind_discipline,
            sched::create_manual_lessons,
            sched::update_manual_lesson,
            sched::delete_manual_lesson,
            sched::import_subjects,
            sched::get_electives,
            sched::decide_electives,
            sched::dismiss_electives,
            sched::set_discipline_hidden,
            sched::discipline_works,
            sched::get_import_prefs,
            sched::set_import_prefs,
            sched::save_exams,
            sched::get_exams,
            grade::get_grading,
            grade::save_grading,
            grade::grading_changes,
            grade::clear_grading,
            grade::create_works_bulk,
            grade::match_rso_item,
            grade::set_assignment_points,
            grade::missing_works,
            grade::create_missing_works,
            grade::get_grading_group,
            grade::save_grading_group,
            grade::dissolve_grading_group,
            grade::check_grading,
            grade::default_grading_scale,
            grade::get_grading_summary,
            grade::list_subject_stats,
            grade::parse_syllabus_response,
            grade::build_syllabus_prompt,
            grade::get_prompt_template,
            grade::set_prompt_template,
            grade::reset_prompt_template,
            mats::list_materials,
            mats::materials_summary,
            mats::pick_and_add_materials,
            mats::add_link,
            mats::rename_material,
            mats::set_material_category,
            mats::delete_material,
            mats::open_material,
            mats::reveal_material,
            mats::get_data_dir,
            mats::reveal_data_dir,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app, _event| {
        // macOS: clicking the Dock icon while the window is hidden brings it back.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            background::show_main(_app);
        }
    });
}
