// Like the drawings, but of text. All of it's in a font of the app.

const STOPS = '<stop offset="0" stop-color="#e01b24"/><stop offset="1" stop-color="#1c71d8"/>';

export default [
  // Styles that parts have, or inherit.
  `<text x="5" y="30" font-size="24" fill="#1c71d8">Ab<tspan fill="#e01b24">cd</tspan>e<tspan
      font-size="50%" baseline-shift="super">2</tspan></text>
    <text x="5" y="60">
      Spaces   are
      <tspan x="5" dy="1.2em">left out</tspan>
    </text>
    <text x="5" y="92" font-size="16" fill="none" stroke="#2ec27e">Outline</text>`,
  // Where it's placed.
  `<path d="M50 0v60M0 80h100" stroke="#c0bfbc"/>
    <text x="50" y="15">start</text>
    <text x="50" y="35" text-anchor="middle">mid<tspan fill="#e01b24">dle</tspan></text>
    <text x="50" y="55" text-anchor="end">end</text>
    <g font-size="14"><text x="2" y="80" alignment-baseline="middle">mxm</text>
      <text x="40" y="80" alignment-baseline="hanging">Top</text>
      <text x="70" y="80" alignment-baseline="text-bottom">gp</text></g>`,
  // Each letter by itself.
  `<text x="5 25 45" y="20" dy="0 5 10" font-size="20">abcd</text>
    <text x="5" y="55" rotate="0 20 40" font-size="16">turning</text>
    <text x="5" y="75" letter-spacing="3">spaced</text>
    <text x="5" y="92" word-spacing="10">a b c</text>`,
  // What can be done with shapes too.
  `<defs><linearGradient id="a">${STOPS}</linearGradient>
      <clipPath id="b"><text x="50" y="85" font-size="36" text-anchor="middle">Clip</text></clipPath></defs>
    <text x="5" y="40" font-size="36" fill="url(#a)" stroke="#000000" stroke-width="0.5">Grad</text>
    <rect y="55" width="100" height="17" fill="#e66100" clip-path="url(#b)"/>
    <rect y="72" width="100" height="28" fill="#813d9c" clip-path="url(#b)"/>`,
  // The lines of text, and text that's see-through.
  `<text x="5" y="20" text-decoration="underline">under</text>
    <text x="50" y="20" text-decoration="line-through" rotate="5">through</text>
    <text x="5" y="50" font-size="20" text-decoration="underline" transform="rotate(-10 5 50)">turned</text>
    <text x="5" y="90" font-size="30" opacity="0.5" stroke="#000000">
      <tspan fill="#1c71d8" stroke-width="4">O</tspan> hi</text>`,
];
