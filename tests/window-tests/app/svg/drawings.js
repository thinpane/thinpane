// Each in a square of 100, as in a file.

const STOPS = '<stop offset="0" stop-color="#e01b24"/><stop offset="1" stop-color="#1c71d8"/>';
const ARROW = `<marker id="arrow" viewBox="0 0 10 10" refX="5" refY="5" markerWidth="5"
  markerHeight="5" orient="auto-start-reverse"><path d="M0 0l10 5l-10 5z" fill="context-stroke"/></marker>`;

export default [
  // Gradients.
  `<defs><linearGradient id="a">${STOPS}</linearGradient></defs>
    <rect x="10" y="10" width="80" height="30" fill="url(#a)"/>
    <circle cx="50" cy="70" r="20" fill="none" stroke="url(#a)" stroke-width="8"/>`,
  `<defs><linearGradient id="a" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="100" y2="100"
      gradientTransform="rotate(45 50 50)">
      <stop offset="20%" stop-color="#f5c211"/><stop offset="50%" stop-color="#f5c211" stop-opacity="0"/>
      <stop offset="50%" stop-color="#813d9c"/></linearGradient></defs>
    <rect x="10" y="10" width="35" height="80" fill="url(#a)"/>
    <rect x="55" y="10" width="35" height="80" fill="url(#a)" fill-opacity="0.5"/>`,
  `<defs><radialGradient id="a">${STOPS}</radialGradient>
      <radialGradient id="b" cx="50%" cy="50%" r="50%" fx="25%" fy="25%">${STOPS}</radialGradient></defs>
    <rect x="5" y="25" width="90" height="20" fill="url(#a)"/>
    <circle cx="50" cy="75" r="20" fill="url(#b)"/>`,
  // Patterns.
  `<defs><pattern id="a" width="10" height="10" patternUnits="userSpaceOnUse"
      patternTransform="rotate(30)"><circle cx="5" cy="5" r="3" fill="#2ec27e"/></pattern>
      <pattern id="b" width="25%" height="50%" viewBox="0 0 10 10">
        <path d="M0 0h10v10z" fill="#e66100"/></pattern></defs>
    <rect x="5" y="5" width="90" height="40" fill="url(#a)" stroke="#000000"/>
    <rect x="5" y="55" width="80" height="40" fill="url(#b)" fill-opacity="0.5"/>`,
  // Clip paths: a shape, some, and one with its own.
  `<defs><clipPath id="a"><path d="M50 5L79 95L3 39h94L21 95z" clip-rule="evenodd"/></clipPath></defs>
    <rect width="100" height="100" fill="#1c71d8" clip-path="url(#a)"/>`,
  `<defs><clipPath id="a"><circle cx="35" cy="50" r="30"/><rect x="60" y="20" width="30" height="60"/></clipPath>
      <clipPath id="b" clip-path="url(#a)"><rect y="35" width="100" height="100"/></clipPath></defs>
    <g transform="scale(1 0.5)"><rect width="100" height="100" fill="#99c1f1" clip-path="url(#a)"/></g>
    <g transform="translate(0 50) scale(1 0.5)" opacity="0.8">
      <rect width="100" height="100" fill="#1a5fb4" clip-path="url(#b)"/></g>`,
  // Masks.
  `<defs><linearGradient id="a"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#000000"/></linearGradient>
      <mask id="b" x="0" y="0" width="1" height="1"><rect width="100" height="100" fill="url(#a)"/><circle cx="25" cy="25" r="10" fill="#000000"/></mask>
      <mask id="c" x="0.25" y="0" width="0.75" height="1" maskContentUnits="objectBoundingBox" mask-type="alpha">
        <circle cx="0.5" cy="0.5" r="0.5" fill="#000000" fill-opacity="0.5"/></mask></defs>
    <rect x="5" y="5" width="90" height="40" fill="#e01b24" mask="url(#b)"/>
    <rect x="5" y="55" width="90" height="40" fill="#e01b24" mask="url(#c)"/>`,
  // Shown somewhere else.
  `<defs><rect id="a" width="20" height="20"/>
      <symbol id="b" viewBox="0 0 10 10"><circle cx="5" cy="5" r="6"/></symbol></defs>
    <use href="#a" x="10" y="10" fill="#e01b24"/>
    <use href="#a" x="40" y="10" fill="#2ec27e" transform="rotate(10)"/>
    <use href="#b" x="10" y="50" width="40" height="40" fill="#1c71d8"/>
    <use href="#b" x="60" y="50" width="20" height="40" fill="#813d9c"/>`,
  // Markers.
  `<defs>${ARROW}</defs>
    <path d="M10 20h40v30" fill="none" stroke="#1c71d8" stroke-width="3" marker-start="url(#arrow)" marker-end="url(#arrow)"/>
    <path d="M10 90C10 50 60 90 80 60" fill="none" stroke="#e01b24" stroke-width="2" marker-end="url(#arrow)"/>
    <polyline points="60,10 70,40 80,10 90,40" fill="none" stroke="#000000" marker-mid="url(#arrow)"/>`,
  // What's wrong isn't shown, or changes nothing.
  `<defs><g id="a"><use href="#a"/><rect x="60" y="10" width="30" height="30"/></g>
      <clipPath id="b"></clipPath></defs>
    <rect x="10" y="10" width="30" height="30" fill="#2ec27e" clip-path="url(#missing)"/>
    <use href="#a" fill="#2ec27e"/>
    <rect x="10" y="60" width="30" height="30" fill="#e01b24" clip-path="url(#b)"/>
    <rect x="60" y="60" width="30" height="30" fill="url(#missing)"/>`,
];
