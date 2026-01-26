let hideSidebar: boolean = $state(false)
export const flipHideSidebarSwitch = () => {hideSidebar = !hideSidebar}
export const isHidden = () => hideSidebar