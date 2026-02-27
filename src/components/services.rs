use leptos::prelude::*;

use super::ui::intersection::use_intersection_observer;

struct ServiceCard {
    title: &'static str,
    description: &'static str,
    href: Option<&'static str>,
    icon: &'static str,
    flagship: bool,
}

const SERVICES: &[ServiceCard] = &[
    ServiceCard {
        title: "Sequoia Map",
        description: "Real-time territory map with war history, guild analytics, and season tracking.",
        href: Some("https://map.seqwawa.com"),
        icon: "M9 20l-5.447-2.724A1 1 0 013 16.382V5.618a1 1 0 011.447-.894L9 7m0 13l6-3m-6 3V7m6 10l4.553 2.276A1 1 0 0021 18.382V7.618a1 1 0 00-.553-.894L15 4m0 13V4m0 0L9 7",
        flagship: true,
    },
    ServiceCard {
        title: "Guild Discord",
        description: "Our community hub — events, war coordination, and general vibes.",
        href: None,
        icon: "M20 13V6a2 2 0 00-2-2H6a2 2 0 00-2 2v7m16 0v5a2 2 0 01-2 2H6a2 2 0 01-2-2v-5m16 0h-2.586a1 1 0 00-.707.293l-2.414 2.414a1 1 0 01-.707.293h-3.172a1 1 0 01-.707-.293l-2.414-2.414A1 1 0 006.586 13H4",
        flagship: false,
    },
    ServiceCard {
        title: "War Room",
        description: "Strategy planning, territory defense schedules, and war call coordination.",
        href: None,
        icon: "M3.055 11H5a2 2 0 012 2v1a2 2 0 002 2 2 2 0 012 2v2.945M8 3.935V5.5A2.5 2.5 0 0010.5 8h.5a2 2 0 012 2 2 2 0 104 0 2 2 0 012-2h1.064M15 20.488V18a2 2 0 012-2h3.064",
        flagship: false,
    },
];

#[component]
pub fn Services() -> impl IntoView {
    let (observer_ref, visible) = use_intersection_observer(0.15);

    view! {
        <section id="services" class="section-padding max-w-6xl mx-auto">
            <div node_ref=observer_ref class=move || {
                if visible.get() { "animate-fade-in-up" } else { "opacity-0" }
            }>
                <h2 class="font-display text-2xl sm:text-3xl text-gold-gradient text-center tracking-wide mb-2">
                    "Services"
                </h2>
                <p class="text-text-secondary text-center mb-12 max-w-md mx-auto">
                    "Tools and resources built by the guild, for the guild."
                </p>

                <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-6">
                    {SERVICES.iter().enumerate().map(|(i, service)| {
                        let delay_class = match i {
                            0 => "delay-100",
                            1 => "delay-200",
                            _ => "delay-300",
                        };
                        let card_extra = if service.flagship {
                            "card-flagship sm:col-span-2 lg:col-span-1"
                        } else {
                            ""
                        };

                        view! {
                            <div class=move || format!(
                                "group relative bg-surface rounded-lg border border-border-subtle p-6 card-hover {} {}",
                                card_extra,
                                if visible.get() { format!("animate-fade-in-up {delay_class}") } else { "opacity-0".to_string() }
                            )>
                                {service.flagship.then(|| view! {
                                    <div class="absolute -top-px -left-px -right-px h-px bg-gradient-to-r from-transparent via-gold/40 to-transparent" />
                                })}

                                <div class=format!(
                                    "w-10 h-10 rounded-lg flex items-center justify-center mb-4 {}",
                                    if service.flagship { "bg-gold/10 text-gold" } else { "bg-border-subtle text-text-secondary group-hover:text-gold transition-colors" }
                                )>
                                    <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5">
                                        <path stroke-linecap="round" stroke-linejoin="round" d=service.icon />
                                    </svg>
                                </div>

                                <h3 class="font-display text-base text-text-primary tracking-wide mb-2">
                                    {service.title}
                                </h3>
                                <p class="text-sm text-text-secondary leading-relaxed">
                                    {service.description}
                                </p>

                                {service.href.map(|href| view! {
                                    <a
                                        href=href
                                        target="_blank"
                                        rel="noopener"
                                        class="mt-4 inline-flex items-center gap-1.5 text-xs font-display text-gold/80 hover:text-gold transition-colors tracking-wide uppercase"
                                    >
                                        "Visit"
                                        <svg class="w-3.5 h-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                                            <path stroke-linecap="round" stroke-linejoin="round" d="M10 6H6a2 2 0 00-2 2v10a2 2 0 002 2h10a2 2 0 002-2v-4M14 4h6m0 0v6m0-6L10 14" />
                                        </svg>
                                    </a>
                                })}

                                {service.flagship.then(|| view! {
                                    <div class="absolute -bottom-px -left-px -right-px h-px bg-gradient-to-r from-transparent via-gold/20 to-transparent" />
                                })}
                            </div>
                        }
                    }).collect::<Vec<_>>()}
                </div>
            </div>
        </section>
    }
}
