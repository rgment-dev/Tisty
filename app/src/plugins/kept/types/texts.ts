// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
export interface TextsDrawArgs {
  /** The Markdown to draw, as a document of Tisty writes it. */
  readonly text: string;
}

export interface TextsOpenLinkArgs {
  /** The number texts.draw gave the link, in its data-link. */
  readonly link: number;
  /** The very text texts.draw was given. */
  readonly text: string;
}

/** Words of the plugin, drawn. */
export interface TextDrawn {
  /** Its HTML, ready to put on the page. */
  readonly html: string;
}
