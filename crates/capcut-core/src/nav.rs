//! Sidebar navigation items and active selection state for AlurStudio.

/// Top-level workspace destinations listed in the left sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarNavItem {
    #[default]
    Home,
    Templates,
    VideoStudio,
    DesignStudio,
    CreateWithAi,
    MarketingTools,
    Library,
}

impl SidebarNavItem {
    /// Primary top-level navigation entries shown above the divider.
    pub const ALL: [Self; 2] = [Self::Home, Self::Templates];
    /// AI creation entries shown under the "Create with AI" section.
    pub const AI_TOOLS: [Self; 2] = [Self::VideoStudio, Self::DesignStudio];
    /// Collapsible submenu entries revealed when clicking "More tools".
    pub const MORE_TOOLS: [Self; 2] = [Self::CreateWithAi, Self::MarketingTools];
    /// Management entries shown under the "Management" section.
    pub const MANAGEMENT: [Self; 1] = [Self::Library];

    /// Display label for the navigation row.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Templates => "Templates",
            Self::VideoStudio => "Video Studio",
            Self::DesignStudio => "Design Studio",
            Self::CreateWithAi => "Create with AI",
            Self::MarketingTools => "Marketing tools",
            Self::Library => "Library",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_sidebar_nav_is_home() {
        assert_eq!(SidebarNavItem::default(), SidebarNavItem::Home);
        assert_eq!(SidebarNavItem::ALL.len(), 2);
        assert_eq!(SidebarNavItem::AI_TOOLS.len(), 2);
        assert_eq!(SidebarNavItem::MORE_TOOLS.len(), 2);
        assert_eq!(SidebarNavItem::MANAGEMENT.len(), 1);
        assert_eq!(SidebarNavItem::Home.label(), "Home");
        assert_eq!(SidebarNavItem::Templates.label(), "Templates");
        assert_eq!(SidebarNavItem::VideoStudio.label(), "Video Studio");
        assert_eq!(SidebarNavItem::DesignStudio.label(), "Design Studio");
        assert_eq!(SidebarNavItem::CreateWithAi.label(), "Create with AI");
        assert_eq!(SidebarNavItem::MarketingTools.label(), "Marketing tools");
        assert_eq!(SidebarNavItem::Library.label(), "Library");
    }
}
