// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type {
  ClockListArgs,
  ClockSetArgs,
  DeviceFindProgramsArgs,
  DeviceRecordArgs,
  LiveDropArgs,
  LiveWatchArgs,
  NoticesShowArgs,
  PermissionsAskArgs,
  PermissionsCheckArgs,
  PlatformListWslArgs,
  SettingsCheckArgs,
  SettingsGetArgs,
  StoreDeleteArgs,
  StoreGetAllArgs,
  StoreGetArgs,
  StoreListArgs,
  StoreSetArgs,
  SyncCheckArgs,
  SyncRunArgs,
  TextsDrawArgs,
  TextsOpenLinkArgs,
} from "./args";
import type {
  Deleted,
  Lacking,
  ListOfClockAlarm,
  ListOfDeviceProgram,
  ListOfKey,
  ListOfStoreCard,
  ListOfWslDistro,
  Opened,
  RoundRun,
  SectionChecked,
  Settled,
  Shown,
  Stored,
  SyncState,
  TextDrawn,
  Watching,
} from "./shapes";

export interface AppMethods {
  /**
   * Shows a notice of the system under the plugin's own name. None goes out while the person writes
   * in focus mode. A newer one of the plugin takes the place of the last. Permission `notices.show`
   * (medium). Part of it needs `ui.open` (minimal) and `ui.views` (minimal) too. Since 1.0.
   */
  "notices.show": { args: NoticesShowArgs; value: Shown };
  /**
   * Has Tisty ask the person for what a method lacks, and answers with what it lacks after that. In
   * a dialog of Tisty's own. Once for a click or a key in the view that asks, within a second, or
   * while one of its commands runs; a yes makes room for one more. Each thing is asked for once
   * until Tisty opens again. Past the limit, or when what lacks can never be given or is the
   * notices the person turned off, it asks nothing and answers what lacks. No permission. Since
   * 1.0.
   */
  "permissions.ask": { args: PermissionsAskArgs; value: Lacking };
  /**
   * Tells what a method would lack if it were called now. With it an option can be left out, or
   * explained before it is offered. It brings up no question. No permission. Since 1.0.
   */
  "permissions.check": { args: PermissionsCheckArgs; value: Lacking };
  /**
   * Lists every Linux the person has on Windows. It reads what is registered and what runs, and
   * starts none. Permission `platform.wsl` (critical). Since 1.0.
   */
  "platform.listWsl": { args: PlatformListWslArgs; value: ListOfWslDistro };
  /**
   * Reads what the person chose for this plugin. Every setting its manifest names, each with its
   * default where nothing was chosen. What each may be is told by its kind in the manifest: true or
   * false for a toggle, a text for a choice or a text, a number for a number, the id of a folder or
   * a list, or null with none. Of a secret, only true or false: whether there is one for its host.
   * Only the person writes them. When one changes, Tisty calls the plugin with settings.changed.
   * Permission `settings.own` (minimal). Since 1.0.
   */
  "settings.get": { args: SettingsGetArgs; value: Readonly<Record<string, unknown>> };
  /**
   * Reads what the plugin kept under a name. What a plugin keeps is its own and stays on this
   * computer, or goes to the person's others when it was kept with sync. A name is one for each
   * thing it hangs from. Permission `store.own` (minimal) or `store.synced` (minimal). Since 1.0.
   */
  "store.get": { args: StoreGetArgs; value: Stored };
  /**
   * Keeps something under a name, in place of what was there. With sync it goes to the person's
   * other computers: of two that keep the same name, the last one stands, and two that keep
   * different names never step on each other. Tisty holds each version of it for good, so keep what
   * is settled, not each step on the way. Kept again with sync as false, it stays here and leaves
   * the others. What hangs from a task that repeats goes on with its next turn, when it is synced.
   * Permission `store.own` (minimal) or `store.synced` (minimal). Since 1.0.
   */
  "store.set": { args: StoreSetArgs; value: null };
  /**
   * Lets go of what the plugin kept under a name. Every other name stays as it is. Permission
   * `store.own` (minimal) or `store.synced` (minimal). Since 1.0.
   */
  "store.delete": { args: StoreDeleteArgs; value: Deleted };
  /**
   * Lists the names the plugin kept something under. In alphabetical order. Permission `store.own`
   * (minimal) or `store.synced` (minimal). Since 1.0.
   */
  "store.list": { args: StoreListArgs; value: ListOfKey };
  /**
   * Tells how this computer syncs and when it last did. It never tells where, with whom or under
   * which account. Permission `sync.read` (medium). Since 1.0.
   */
  "sync.check": { args: SyncCheckArgs; value: SyncState };
  /**
   * Sets out a round of sync, both ways, as one of Tisty's own. Only while a command of the plugin
   * runs or its view is in front, and only when Tisty itself would sync. One held back or with
   * nothing to sync through does not count for the day. Permission `sync.run` (risky). Since 1.0.
   */
  "sync.run": { args: SyncRunArgs; value: RoundRun };
  /**
   * Asks Tisty to wake the plugin at a time, once or again and again, or to stop. The person sees
   * it in Settings and may turn it off there: from then on it is declined, under that name. Only an
   * open page sets the first one, so a plugin whose page nothing else opens says awake in its
   * manifest. All the alarms of a plugin wake it a limited number of times a day, and what does not
   * fit comes once the next day. Permission `clock.own` (minimal). Since 1.1.
   */
  "clock.set": { args: ClockSetArgs; value: Opened };
  /**
   * Lists the alarms the plugin has set. Its own and no other's. One that has come and does not
   * repeat is not there, and one the person turned off is. Permission `clock.own` (minimal). Since
   * 1.1.
   */
  "clock.list": { args: ClockListArgs; value: ListOfClockAlarm };
  /**
   * Tells whether some programs are on this computer. Only those its permission names in the
   * manifest, which the person read before their yes. It never says where a program is, nor its
   * version, nor what else is installed, and nothing is run. Tisty looks where a terminal of the
   * person would, and in the usual folders of what installs programs. A folder that does not answer
   * within three seconds, as one of a network that is gone, is left out. Permission
   * `device.programs` (medium). Since 1.1.
   */
  "device.findPrograms": { args: DeviceFindProgramsArgs; value: ListOfDeviceProgram };
  /**
   * Records sound or takes a photo, and keeps it as a file inside Tisty. A window of Tisty records:
   * it says who asks, a sign is in sight while it goes on, and the person stops it when they want.
   * The plugin learns of the file only once the person accepts it, and closing the page that asked
   * ends it. Once the person accepts, the file stays in Tisty even if that page closes before the
   * answer comes. Nothing uses the file until the plugin puts it in a document or a task.
   * Permission `device.record` (risky). Since 1.1.
   */
  "device.record": { args: DeviceRecordArgs; value: Settled };
  /**
   * Asks for something Tisty holds, and hears of it each time it changes. Any call marked
   * x-tisty-watch: one that reads what Tisty already knows, with the permission of that call.
   * live.changed brings it the first time and on each change, every page in one, and says nothing
   * when it is as it was. Of what only grows, a change may bring only what is new or changed, as
   * kind more, for the page to join to what it has. docs.draw always draws what the document says
   * now, whatever the print. It ends when the page closes, and a page watches up to 16 things.
   * Neither the network nor a program can be watched. No permission. Since 1.1.
   */
  "live.watch": { args: LiveWatchArgs; value: Watching };
  /** Stops watching. One that is over already is no error. No permission. Since 1.1. */
  "live.drop": { args: LiveDropArgs; value: null };
  /**
   * Tells whether a page of the settings of Tisty is on, off or waiting for the person. Only that,
   * and never why nor what is in it. Of agents it is what Tisty itself adds to the agents of this
   * computer, and of notices, whether the person lets Tisty show them on the screen, whatever the
   * system says. The other pages have nothing to turn on or off, so they have no state. Permission
   * `settings.state` (medium). Since 1.1.
   */
  "settings.check": { args: SettingsCheckArgs; value: SectionChecked };
  /**
   * Reads what the plugin keeps, with what each hangs from. One name on every task it was kept for,
   * or all there is, in pages. What hangs from something the plugin may not read, or that is in the
   * trash, is left out as if it were not there. Permission `store.own` (minimal) or `store.synced`
   * (minimal). Since 1.1.
   */
  "store.getAll": { args: StoreGetAllArgs; value: ListOfStoreCard };
  /**
   * Draws a Markdown text the plugin already has, with no document behind it. The same HTML
   * docs.draw gives, to be seen with words.css of the sdk: its formulas as MathML, its code in
   * color and its diagrams drawn, in the light or dark Tisty wears now. What the text names is
   * never opened, whether it is there or not: a document, a task, a file, a picture or a sound is a
   * link with the words written in the text, a widget is its code, and nothing is asked of the
   * internet. Put it on the page as it comes. A text said little by little is drawn whole again
   * each time. htmlCharacters counts the characters of the HTML before its diagrams are drawn, so
   * what arrives may be longer. No permission. Since 1.1.
   */
  "texts.draw": { args: TextsDrawArgs; value: TextDrawn };
  /**
   * Opens one link of a text texts.draw drew, by its number. Once for a click or a key in the frame
   * that asks, within a second. An address of the internet or of mail is shown whole to the person
   * first, each time, and they say whether it opens. A document, a task or a file opens only when
   * the plugin already reaches it, and the answer is the same when it does not. Permission
   * `ui.open` (minimal). Since 1.1.
   */
  "texts.openLink": { args: TextsOpenLinkArgs; value: Opened };
}
