// uPlot, loaded when a plot is first shown: it is the board's only chart and needs a
// real screen (tests replace this module).
export const loadUPlot = () => import("uplot").then((m) => m.default);
