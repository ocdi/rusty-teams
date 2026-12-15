use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::{Dialog, DialogFooter};
use gpui_kit::component::{WindowExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::ActivityPanel;
use crate::activity::{ActivityCenter, ActivityLink};
use crate::i18n::{tr, tr_with};
use crate::notify::NotificationCenter;
use crate::theme;

impl ActivityPanel {
    pub(in crate::views) fn finish_open(
        &self,
        id: &str,
        opened_in_app: bool,
        notifications: &Entity<NotificationCenter>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if opened_in_app {
            self.activity
                .update(cx, |center, cx| center.mark_read(id, cx));
            return;
        }
        let Some(entry) = self.activity.read(cx).feed().get(id) else {
            return;
        };
        let Some(link) = entry.link.clone() else {
            self.app.update(cx, |state, cx| {
                state.raise_notice(tr("activity.cannot_open"), None, cx)
            });
            return;
        };
        let action = ExternalOpen {
            activity: self.activity.clone(),
            notifications: notifications.clone(),
            id: id.to_owned(),
            link,
        };
        if action.link.rule.as_ref().is_some_and(|rule| {
            notifications
                .read(cx)
                .settings()
                .activity_links
                .contains(rule)
        }) {
            action.open(false, cx);
        } else {
            action.confirm(window, cx);
        }
    }
}

struct ExternalOpen {
    activity: Entity<ActivityCenter>,
    notifications: Entity<NotificationCenter>,
    id: String,
    link: ActivityLink,
}

impl ExternalOpen {
    fn open(&self, remember: bool, cx: &mut App) {
        if remember && let Some(rule) = &self.link.rule {
            self.notifications.update(cx, |center, cx| {
                center.update_settings(cx, |settings| {
                    if !settings.activity_links.contains(rule) {
                        settings.activity_links.push(rule.clone());
                    }
                })
            });
        }
        app_base::open_link::open_url(cx, self.link.url.as_str());
        self.activity
            .update(cx, |center, cx| center.mark_read(&self.id, cx));
    }

    fn confirm(self, window: &mut Window, cx: &mut App) {
        let action = Rc::new(self);
        let remember = Rc::new(Cell::new(false));
        window.open_dialog(cx, move |dialog: Dialog, _, _| {
            let title = match &action.link.app {
                Some(app) => tr_with("activity.open_app", &[("app", app)]),
                None => tr("activity.open_external"),
            };
            let detail = if action.link.is_web() {
                tr("activity.browser_detail")
            } else {
                tr("activity.external_detail")
            };
            let body = v_flex()
                .gap(px(10.))
                .text_color(theme::text())
                .child(detail)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(action.link.destination()),
                )
                .when(action.link.rule.is_some(), |body| {
                    let remember = remember.clone();
                    body.child(
                        Checkbox::new("activity-remember")
                            .debug_selector(|| "activity-remember".into())
                            .checked(remember.get())
                            .label(tr("activity.remember_app"))
                            .on_click(move |checked, window, _| {
                                remember.set(*checked);
                                window.refresh();
                            }),
                    )
                });
            let (action, remember) = (action.clone(), remember.clone());
            let footer = DialogFooter::new()
                .child(
                    Button::new("activity-cancel")
                        .debug_selector(|| "activity-cancel".into())
                        .label(tr("common.cancel"))
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                )
                .child(
                    Button::new("activity-open")
                        .debug_selector(|| "activity-open".into())
                        .primary()
                        .label(tr("common.open"))
                        .on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            action.open(remember.get(), cx);
                        }),
                );
            dialog.title(title).w(px(440.)).child(body).footer(footer)
        });
    }
}
