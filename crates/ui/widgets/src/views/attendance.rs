use std::sync::Arc;

use calling::meeting::LiveAttendance;
use gpui_kit::component::{button::Button, h_flex, popover::Popover, v_flex};
use gpui_kit::*;

use super::avatar::person_avatar;
use crate::{app_state::AppState, i18n::tr};

pub fn people_popover(
    id: &'static str,
    app: Entity<AppState>,
    attendance: Arc<LiveAttendance>,
    button: Button,
) -> AnyElement {
    Popover::new(id)
        .anchor(Anchor::TopRight)
        .offset(px(6.))
        .trigger(button.tooltip(tr("calls.prejoin.in_meeting")))
        .content(move |_, _, cx| {
            let state = app.read(cx);
            v_flex()
                .w(px(250.))
                .gap(px(6.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("calls.prejoin.in_meeting")),
                )
                .child(
                    v_flex()
                        .id("prejoin-people-list")
                        .max_h(px(280.))
                        .overflow_y_scroll()
                        .children(attendance.people.iter().map(|person| {
                            h_flex()
                                .flex_none()
                                .py(px(4.))
                                .gap(px(8.))
                                .child(person_avatar(
                                    &state.directory,
                                    person.user_id.as_deref(),
                                    &person.name,
                                    28.,
                                ))
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex_1()
                                        .truncate()
                                        .child(person.name.clone()),
                                )
                        })),
                )
        })
        .into_any_element()
}
