// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
export interface ViewChangedArgs {
  /**
   * The task or the document the person has open now, named as links.getCard takes it. It is left
   * out when nothing is open and when the plugin may not read what is, and it does not say which.
   */
  readonly near?: string;
}
