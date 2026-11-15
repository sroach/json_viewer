use leptos::prelude::*;
use crate::app::ViewTab;

#[component]
pub fn ViewTabs(active_tab: RwSignal<ViewTab>) -> impl IntoView {
    view! {
        <div class="tab-bar">
            {ViewTab::all().iter().map(|&tab| {
                let tab_label = tab.label();
                view! {
                    <button
                        class=move || format!(
                            "tab-button{}",
                            if active_tab.get() == tab { " active" } else { "" }
                        )
                        on:click=move |_| active_tab.set(tab)
                    >
                        {tab_label}
                    </button>
                }
            }).collect_view()}
        </div>
    }
}
