use aviutl2::{
    AnyResult,
    generic::{
        EditSection, GenericPlugin, GenericPluginTable, GlobalEditHandle, HostAppHandle,
        ProjectFile, SubPlugin,
    },
};

pub static EDIT_HANDLE: GlobalEditHandle = GlobalEditHandle::new();

#[aviutl2::plugin(GenericPlugin)]
pub struct EffectInspectorPlugin {
    module: SubPlugin<crate::script_module::InspectorModule>,
}

impl GenericPlugin for EffectInspectorPlugin {
    fn new(info: aviutl2::AviUtl2Info) -> AnyResult<Self> {
        let _ = aviutl2::tracing_subscriber::fmt()
            .with_max_level(aviutl2::tracing::Level::INFO)
            .event_format(aviutl2::logger::AviUtl2Formatter)
            .with_writer(aviutl2::logger::AviUtl2LogWriter)
            .try_init();
        let module = SubPlugin::new_script_module(&info)?;
        Ok(Self { module })
    }

    fn plugin_info(&self) -> GenericPluginTable {
        GenericPluginTable {
            name: "Effect Inspector Su".to_string(),
            information: format!("Effect Inspector Su v{} by Suzuke", env!("CARGO_PKG_VERSION")),
        }
    }

    fn register(&mut self, registry: &mut HostAppHandle) {
        registry.register_script_module(Some("effect_inspector_Su"), &self.module);
        EDIT_HANDLE.init(registry.create_edit_handle());
    }

    fn on_project_load(&mut self, _project: &mut ProjectFile) {
        crate::style::mark_config_ready();
        crate::inspector::preload_effect_catalog();
        crate::ranges::clear_script_cache();
    }

    fn on_clear_cache(&mut self, _edit_section: &EditSection) {
        crate::inspector::clear_effect_catalog();
        crate::ranges::clear_script_cache();
        crate::inspector::preload_effect_catalog();
    }
}

aviutl2::register_generic_plugin!(EffectInspectorPlugin);
