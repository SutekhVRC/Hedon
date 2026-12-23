import type { WalkStep, Walkthrough } from "@/extensions/types";

/*
 * The app's walkthroughs, offered on the tour's cards. Each step knows it's
 * done from what the window shows (data-tour marks and the state they
 * carry), so nothing here needs the app's state.
 */

const has = (selector: string) => document.querySelector(selector) != null;

const hedonOn = () => has('[data-tour="power"][aria-pressed="true"]');
const toysOpen = () => has('[data-tour="toy-list"]');
const toyOpen = () => has('[data-tour="motors"]');
const connectedToys = () =>
  Number(
    document
      .querySelector('[data-tour="toy-list"]')
      ?.getAttribute("data-connected") ?? 0,
  );

const turnOn: WalkStep = {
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

/**
 * Look for toys, done once one more toy is connected than when the list
 * was first seen (it isn't on screen before Toys is open)
 */
function lookForToys(): WalkStep {
  let before: number | null = null;
  return {
    id: "look",
    target: "find-toys",
    title: "Look for toys",
    text: "Switch your toy on, keep it close, and press Look for toys. It shows up in the list once it connects.",
    done: () => {
      if (!toysOpen()) return false;
      before ??= connectedToys();
      return connectedToys() > before;
    },
  };
}

/*
 * Each walkthrough starts from wherever the user is: everything its goal
 * needs is a step of its own, passed over when it's done already (Hedon on,
 * a toy connected). Another goal is offered after the last step instead
 * (Walkthrough.next).
 */

export const SET_UP_SPS: Walkthrough = {
  id: "set-up-sps",
  label: "Set up SPS",
  steps: () => [
    turnOn,
    openToys,
    // Only without a connected toy
    { ...lookForToys(), skip: () => connectedToys() > 0 },
    {
      id: "pick-toy",
      target: "toy-list",
      title: "Pick a toy",
      text: "Click the toy your avatar's SPS should drive.",
      done: toyOpen,
    },
    {
      id: "pick-motor",
      target: "motors",
      title: "Pick a motor",
      text: "Each motor has its own settings. Pick the one SPS should drive, and come back later for the others.",
      skip: () =>
        document.querySelectorAll('[data-tour="motors"] [role="tab"]').length <=
        1,
    },
    {
      id: "processor",
      target: "processor",
      title: "Choose SPS",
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
    {
      id: "test",
      target: "test",
      title: "Feel it (optional)",
      text: "Press Test for a short run at a power you choose.",
    },
    {
      id: "vrchat",
      target: "vrchat",
      title: "Turn on OSC in VRChat",
      text: "In VRChat's Action Menu, go to Options > OSC and turn it on. This icon lights up once VRChat's data arrives.",
      done: () => has('[data-tour="vrchat"][data-light="ok"]'),
    },
    {
      id: "sps-done",
      title: "That's it!",
      text: "Try it in VRChat. You don't need to add any SPS parameters, the processor reads them all.",
    },
  ],
};

export const CONNECT_TOY: Walkthrough = {
  id: "connect-toy",
  label: "Connect a toy",
  next: [SET_UP_SPS],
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
