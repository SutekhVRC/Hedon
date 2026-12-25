import type { WalkStep, Walkthrough } from "@/extensions/types";

/*
 * The app's walkthroughs, offered on the tour's cards. Each step knows it's
 * done from what the window shows (data-tour marks and the state they
 * carry), so nothing here needs the app's state.
 *
 * Each walkthrough starts from wherever the user is: everything its goal
 * needs is a step of its own, passed over when it's done already (Hedon on,
 * a toy connected). Another goal is offered after the last step instead
 * (Walkthrough.next), or on a step as a way round it (WalkStep.offers).
 */

// Shared with apps built on Hedon, for their own walkthroughs

/** Whether the window shows something matching `selector` */
export const has = (selector: string) =>
  document.querySelector(selector) != null;
/** A number an element carries in `attribute` (0 without it) */
export const count = (selector: string, attribute: string) =>
  Number(document.querySelector(selector)?.getAttribute(attribute) ?? 0);

const hedonOn = () => has('[data-tour="power"][aria-pressed="true"]');
const toysOpen = () => has('[data-tour="toy-list"]');
const toyOpen = () => has('[data-tour="motors"]');
const settingsOpen = () => has('[data-section="toys"]');
const vrchatArriving = () => has('[data-tour="vrchat"][data-light="ok"]');
const connectedToys = () => count('[data-tour="toy-list"]', "data-connected");
const parameters = () => count('[data-tour="parameters"]', "data-count");

/**
 * Done once `measure` is above what it was when `ready` first held (what it
 * counts isn't on screen before then)
 */
export function oneMore(ready: () => boolean, measure: () => number) {
  let before: number | null = null;
  return () => {
    if (!ready()) return false;
    before ??= measure();
    return measure() > before;
  };
}

export const turnOn: WalkStep = {
  id: "power",
  target: "power",
  title: "Turn Hedon on",
  text: "Press On. While it's on, Hedon finds your toys and listens to VRChat.",
  done: hedonOn,
};

const openToys: WalkStep = {
  id: "open-toys",
  target: "toys",
  title: "Open Toys",
  text: "Click Toys in the sidebar.",
  done: toysOpen,
};

const openSettings: WalkStep = {
  id: "open-settings",
  target: "settings",
  title: "Open Settings",
  text: "Click Settings in the sidebar.",
  done: settingsOpen,
};

const pickToy = (text: string): WalkStep => ({
  id: "pick-toy",
  target: "toy-list",
  title: "Pick a toy",
  text,
  done: toyOpen,
});

const pickMotor = (text: string): WalkStep => ({
  id: "pick-motor",
  target: "motors",
  title: "Pick a motor",
  text,
  skip: () =>
    document.querySelectorAll('[data-tour="motors"] [role="tab"]').length <= 1,
});

const test: WalkStep = {
  id: "test",
  target: "test",
  title: "Feel it (optional)",
  text: "Press Test for a short run at a power you choose.",
};

const oscOn: WalkStep = {
  id: "vrchat",
  target: "vrchat",
  title: "Turn on OSC in VRChat",
  text: "In VRChat's Action Menu, go to Options > OSC and turn it on. This icon lights up once VRChat's data arrives.",
  done: vrchatArriving,
};

// Made per walkthrough, as it counts from when it's first seen
const lookForToys = (): WalkStep => ({
  id: "look",
  target: "find-toys",
  title: "Look for toys",
  text: "Switch your toy on, keep it close, and press Look for toys. It shows up in the list once it connects.",
  done: oneMore(toysOpen, connectedToys),
  offers: [USE_INTIFACE],
});

export const SET_UP_SPS: Walkthrough = {
  id: "set-up-sps",
  label: "Set up SPS",
  steps: () => [
    turnOn,
    openToys,
    // Only without a connected toy
    { ...lookForToys(), skip: () => connectedToys() > 0 },
    pickToy("Click the toy your avatar's SPS should drive."),
    pickMotor(
      "Each motor has its own settings. Pick the one SPS should drive, and come back later for the others.",
    ),
    {
      id: "processor",
      target: "processor",
      title: "Choose SPS",
      aim: '[data-value="Sps"]',
      text: "Set Processor to SPS. The motor then follows your avatar's sockets and plugs by itself.",
      done: () => has('[data-tour="processor"][data-value="Sps"]'),
    },
    {
      id: "processor-mode",
      target: "processor-mode",
      title: "How it feels",
      text: "Raw follows depth exactly. Rate follows strokes, so quick ones are strong and slow ones gentle. Raw is a good start.",
    },
    {
      id: "input-filter",
      target: "input-filter",
      title: "Only some sockets? (optional)",
      text: "Type part of a socket's name, like Mouth, and press Enter. Capitals count. Leave it empty to react to all of them.",
    },
    test,
    oscOn,
    {
      id: "sps-done",
      title: "That's it!",
      text: "Try it in VRChat. You don't need to add any SPS parameters, the processor reads them all.",
    },
  ],
};

export const OWN_PARAMETER: Walkthrough = {
  id: "own-parameter",
  label: "Use your own parameter",
  steps: () => [
    turnOn,
    openToys,
    pickToy("Click the toy to set up."),
    pickMotor(
      "Each motor has its own settings. Pick one, and come back later for the others.",
    ),
    {
      id: "add-parameter",
      target: "add-parameter",
      title: "Add a parameter",
      text: "Click here and pick one of your avatar's parameters, like a contact. Type to search them all.",
      done: oneMore(toyOpen, parameters),
    },
    {
      id: "parameter-mode",
      target: "parameter-mode",
      title: "How it feels",
      text: "Raw follows the value. Constant is for on or off ones, like a toggle. Rate follows how fast it moves. Raw is a good start.",
    },
    test,
    oscOn,
    {
      id: "parameter-done",
      title: "That's it!",
      text: "Try it in VRChat. The bar beside the parameter moves when VRChat sends it. If it never does, reset VRChat's OSC configs in Settings > Troubleshooting and reload your avatar.",
    },
  ],
};

export const CONNECT_TOY: Walkthrough = {
  id: "connect-toy",
  label: "Connect a toy",
  next: [SET_UP_SPS, OWN_PARAMETER],
  steps: () => [
    turnOn,
    openToys,
    lookForToys(),
    {
      id: "connected",
      title: "Connected!",
      text: "Next, tell it what on your avatar drives it.",
    },
  ],
};

const intifaceConnected = () =>
  has('[data-tour="toy-connection"][data-value="Intiface"][data-light="ok"]');

export const USE_INTIFACE: Walkthrough = {
  id: "use-intiface",
  label: "No Bluetooth? Use Intiface",
  next: [CONNECT_TOY],
  steps: () => [
    {
      id: "start-intiface",
      title: "Start Intiface Central",
      text: "On your phone or another computer on the same Wi-Fi, open Intiface Central and press Start Server. Keep the address it shows handy.",
      skip: intifaceConnected,
    },
    turnOn,
    openSettings,
    {
      id: "toy-connection",
      target: "toy-connection",
      title: "Choose Intiface",
      aim: '[data-value="Intiface"]',
      text: "Set Toy connection to Intiface.",
      done: () => has('[data-tour="toy-connection"][data-value="Intiface"]'),
    },
    {
      id: "intiface-address",
      target: "intiface-address",
      title: "Type its address",
      text: "Type the address Intiface shows, like 192.168.1.20:12345, and press Enter. On this computer, it's 127.0.0.1:12345.",
      done: intifaceConnected,
    },
    {
      id: "intiface-done",
      title: "Connected to Intiface!",
      text: "Connect your toys in Intiface, or press Look for toys in Hedon.",
    },
  ],
};

export const FIX_VRCHAT: Walkthrough = {
  id: "fix-vrchat",
  label: "VRChat's data isn't arriving",
  steps: () => [
    turnOn,
    oscOn,
    {
      id: "osc-again",
      target: "vrchat",
      title: "Turn it off and on",
      text: "Still waiting? Turn OSC off and on again in the same menu. VRChat can take up to 30 seconds to find Hedon.",
      done: vrchatArriving,
      skip: vrchatArriving,
    },
    {
      id: "vrchat-done",
      title: () => (vrchatArriving() ? "It's arriving!" : "Still nothing?"),
      text: () =>
        vrchatArriving()
          ? "VRChat and Hedon are talking. Your toys can follow your avatar now."
          : "A firewall blocking Hedon can cause this, or try Manual under Settings > VRChat. After many hours, VRChat can stop finding new apps until it restarts. The FAQ in the guide has more, or ask in the Discord with your log file.",
    },
  ],
};
