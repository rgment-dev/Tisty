// The value comes from `features.toml` at build time; this module is only the seam tests mock.
export const PICK_UP_AND_RELAY: boolean = __TISTY_FLAG_RELAY__;
export const PHONE_JOINING: boolean = __TISTY_FLAG_PHONE__;
export const COMMUNITY_PLUGINS: boolean = __TISTY_FLAG_COMMUNITY_PLUGINS__;
export const PLUGIN_API_NEXT: boolean = __TISTY_FLAG_PLUGIN_API_NEXT__;
export const PLUGIN_TALKS: boolean = __TISTY_FLAG_PLUGIN_TALKS__;
