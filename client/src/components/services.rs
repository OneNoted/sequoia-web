use leptos::prelude::*;
use leptos_router::components::A;

use super::ui::intersection::use_intersection_observer;

struct ServiceCard {
    title: &'static str,
    description: &'static str,
    href: Option<&'static str>,
    icon: &'static str,
    flagship: bool,
    internal: bool,
}

const SERVICES: &[ServiceCard] = &[
    ServiceCard {
        title: "Sequoia Map",
        description: "Real-time territory map with war history, guild analytics, and season tracking.",
        href: Some("https://map.seqwawa.com"),
        icon: "M9 20l-5.447-2.724A1 1 0 013 16.382V5.618a1 1 0 011.447-.894L9 7m0 13l6-3m-6 3V7m6 10l4.553 2.276A1 1 0 0021 18.382V7.618a1 1 0 00-.553-.894L15 4m0 13V4m0 0L9 7",
        flagship: true,
        internal: false,
    },
    ServiceCard {
        title: "Guild Discord",
        description: "Our community hub for events, war coordination, and member support.",
        href: Some("https://discord.gg/seq"),
        icon: "M20 13V6a2 2 0 00-2-2H6a2 2 0 00-2 2v7m16 0v5a2 2 0 01-2 2H6a2 2 0 01-2-2v-5m16 0h-2.586a1 1 0 00-.707.293l-2.414 2.414a1 1 0 01-.707.293h-3.172a1 1 0 01-.707-.293l-2.414-2.414A1 1 0 006.586 13H4",
        flagship: false,
        internal: false,
    },
    ServiceCard {
        title: "Guides",
        description: "Class builds, raid strategies, leveling paths, and gear progression tips.",
        href: Some("/guides"),
        icon: "M12 6.042A8.967 8.967 0 006 3.75c-1.052 0-2.062.18-3 .512v14.25A8.987 8.987 0 016 18c2.305 0 4.408.867 6 2.292m0-14.25a8.966 8.966 0 016-2.292c1.052 0 2.062.18 3 .512v14.25A8.987 8.987 0 0018 18a8.967 8.967 0 00-6 2.292m0-14.25v14.25",
        flagship: false,
        internal: true,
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
                <h2 class="font-display text-2xl sm:text-3xl text-gold-gradient text-center tracking-wide mb-12">
                    "Services"
                </h2>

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

                                {service.href.map(|href| {
                                    if service.internal {
                                        view! {
                                            <A href=href attr:class="mt-4 inline-flex items-center gap-1.5 text-xs font-display text-gold/80 hover:text-gold transition-colors tracking-wide uppercase">
                                                "Explore"
                                                <svg class="w-3.5 h-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                                                    <path stroke-linecap="round" stroke-linejoin="round" d="M13 7l5 5m0 0l-5 5m5-5H6" />
                                                </svg>
                                            </A>
                                        }.into_any()
                                    } else {
                                        view! {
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
                                        }.into_any()
                                    }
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
