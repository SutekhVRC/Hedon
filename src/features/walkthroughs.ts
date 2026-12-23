import type { Walkthrough } from "@/extensions/types";

/*
 * The app's walkthroughs, offered on the tour's cards. Each step knows it's
 * done from what the window shows (data-tour marks and the state they
 * carry), so nothing here needs the app's state.
 */

const has = (selector: string) => document.querySelector(selector) != null;

const hedonOn = () => has('[data-tour="power"][aria-pressed="true"]');
const toysOpen = () => has('[data-tour="toy-list"]');
const toyOpen = () => has('[role="tablist"][aria-label="Motors"]');
const connectedToys = () =>
  Number(
    document
      .querySelector('[data-tour="toy-list"]')
      ?.getAttribute("data-connected") ?? 0,
  );

const turnOn = {
  id: "power",
  target: "power",
  title: "Turn Hedon on",
  text: "Press On. Hedon needs to be on to look for toys.",
  done: hedonOn,
};

const openToys = {
  id: "open-toys",
  target: "toys",
  title: "Open Toys",
  text: "Click Toys in the sidebar.",
  done: toysOpen,
};

export const CONNECT_TOY: Walkthrough = {
  id: "connect-toy",
  label: "Connect a toy",
  steps: () => {
    // Done once one more toy is connected than when the list was first
    // seen (it isn't on screen before Toys is open)
    let before: number | null = null;
    const oneMore = () => {
      if (!toysOpen()) return false;
      before ??= connectedToys();
      return connectedToys() > before;
    };
    return [
      turnOn,
      openToys,
      {
        id: "look",
        target: "find-toys",
        title: "Look for toys",
        text: "Switch your toy on, keep it close, and press Look for toys. It shows up in the list once it connects.",
        done: oneMore,
      },
      {
        id: "connected",
        title: "Connected!",
        text: "Click your toy in the list for its settings. Then tell it what on your avatar drives it, for example with SPS.",
      },
    ];
  },
};

export const SET_UP_SPS: Walkthrough = {
  id: "set-up-sps",
  label: "Set up SPS",
  steps: () => [
    { ...openToys, done: () => toysOpen() || toyOpen() },
    {
      id: "pick-toy",
      target: "toy-list",
      title: "Pick a toy",
      text: "Click the toy your avatar's SPS should drive.",
      done: toyOpen,
    },
    {
      id: "processor",
      target: "processor",
      title: "Choose SPS",
      text: "Set Processor to SPS. This motor then follows your avatar's sockets and plugs by itself.",
      done: () => has('[data-tour="processor"][data-value="Sps"]'),
    },
    {
      id: "sps-done",
      title: "That's it",
      text: "No SPS parameters needed in Parameters, the processor reads them all. To react to some sockets only, add their names under Input filter. Make sure OSC is on in VRChat.",
    },
  ],
};
