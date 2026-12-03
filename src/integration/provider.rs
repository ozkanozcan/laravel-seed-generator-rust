use ::laravel::config::{Config, Env};
use ::laravel::container::Registrar;
use ::laravel::foundation::ServiceProvider;

use super::command::Iseed;

/// Registers the `iseed` config section and the `iseed` command.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_seed_generator::IseedServiceProvider);
/// })
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct IseedServiceProvider;

impl ServiceProvider for IseedServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.commands().add::<Iseed>();
    }
}
