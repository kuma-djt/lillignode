// The signs, program shapes and colours both pages draw with: kept once, here.
// Loaded before the page's own script (next.js, hub.js).
"use strict";
window.LG_SIGNS = (() => {
  const C = { orange: "#E39A55", teal: "#4FB3A5", copper: "#C17B3E" };

  // ---------- signs, icons, the cap ----------
  const SIGN = {
    work: `<svg width="12" height="12" viewBox="0 0 12 12" fill="none"><path d="M6 1.25a4.75 4.75 0 1 1-4.75 4.75" stroke="${C.teal}" stroke-width="1.8" stroke-linecap="round"/></svg>`,
    need: `<svg width="12" height="12" viewBox="0 0 12 12"><rect x="5" y="1" width="2" height="6.5" rx="1" fill="${C.orange}"/><circle cx="6" cy="9.8" r="1.15" fill="${C.orange}"/></svg>`,
    done: '<svg width="12" height="12" viewBox="0 0 12 12"><circle cx="6" cy="6" r="3.75" fill="currentColor"/></svg>',
    idle: '<svg width="12" height="12" viewBox="0 0 12 12" fill="none"><circle cx="6" cy="6" r="3.5" stroke="currentColor" stroke-opacity=".6" stroke-width="1.5"/></svg>',
    stop: '<svg width="12" height="12" viewBox="0 0 12 12" fill="none"><rect x="1" y="1" width="10" height="10" rx="2" stroke="currentColor" stroke-width="1.4"/><path d="M4 4l4 4M8 4l-4 4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/></svg>',
    unknown: '<svg width="12" height="12" viewBox="0 0 12 12" fill="none"><circle cx="6" cy="6" r="5" stroke="currentColor" stroke-opacity=".45" stroke-width="1.2" stroke-dasharray="2 1.6"/><path d="M4.7 4.6a1.4 1.4 0 1 1 1.9 1.3c-.4.2-.6.4-.6.8v.2" stroke="currentColor" stroke-opacity=".7" stroke-width="1.1" stroke-linecap="round"/><circle cx="6" cy="8.6" r=".7" fill="currentColor" fill-opacity=".7"/></svg>',
    start: '<svg width="12" height="12" viewBox="0 0 12 12"><circle cx="2" cy="6" r="1.2" fill="currentColor"/><circle cx="6" cy="6" r="1.2" fill="currentColor"/><circle cx="10" cy="6" r="1.2" fill="currentColor"/></svg>',
    exit: '<svg width="12" height="12" viewBox="0 0 12 12"><rect x="2.5" y="5.3" width="7" height="1.4" rx=".7" fill="currentColor" fill-opacity=".45"/></svg>',
  };
  const WORD = { work: "Working", need: "Needs you", done: "Done", idle: "Idle", stop: "Stopped", unknown: "No report", start: "Starting", exit: "Exited" };
  const PROG = {
    ring: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><circle cx="6" cy="6" r="4" stroke="currentColor" stroke-width="1.6"/><circle cx="6" cy="6" r="1.3" fill="currentColor"/></svg>',
    hex: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.3 10.2 3.7v4.6L6 10.7 1.8 8.3V3.7z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    prompt: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M2 3.5 5 6 2 8.5M6.5 9h4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    diamond: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.4 10.6 6 6 10.6 1.4 6z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    triangle: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.8 10.6 10H1.4z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    square: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><rect x="2" y="2" width="8" height="8" rx="1" stroke="currentColor" stroke-width="1.5"/></svg>',
    pentagon: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.5 10.6 4.9 8.8 10.3H3.2L1.4 4.9z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    star: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.2 7.4 4.6 10.8 6 7.4 7.4 6 10.8 4.6 7.4 1.2 6 4.6 4.6z" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/></svg>',
    moon: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M10.3 7.4A4.6 4.6 0 1 1 4.6 1.7a3.7 3.7 0 0 0 5.7 5.7z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>',
    // Each maker's own mark for its agent, as drawn in LobeHub Icons 1.107.0 (MIT) and not changed, in
    // its own colours where it has them: see TRADEMARKS.md. The shapes above are for any other program.
    claudecode: '<svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd"><path clip-rule="evenodd" d="M20.998 10.949H24v3.102h-3v3.028h-1.487V20H18v-2.921h-1.487V20H15v-2.921H9V20H7.488v-2.921H6V20H4.487v-2.921H3V14.05H0V10.95h3V5h17.998v5.949zM6 10.949h1.488V8.102H6v2.847zm10.51 0H18V8.102h-1.49v2.847z" fill="#D97757" fill-rule="evenodd"></path></svg>',
    grok: '<svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd"><path d="M9.27 15.29l7.978-5.897c.391-.29.95-.177 1.137.272.98 2.369.542 5.215-1.41 7.169-1.951 1.954-4.667 2.382-7.149 1.406l-2.711 1.257c3.889 2.661 8.611 2.003 11.562-.953 2.341-2.344 3.066-5.539 2.388-8.42l.006.007c-.983-4.232.242-5.924 2.75-9.383.06-.082.12-.164.179-.248l-3.301 3.305v-.01L9.267 15.292M7.623 16.723c-2.792-2.67-2.31-6.801.071-9.184 1.761-1.763 4.647-2.483 7.166-1.425l2.705-1.25a7.808 7.808 0 00-1.829-1A8.975 8.975 0 005.984 5.83c-2.533 2.536-3.33 6.436-1.962 9.764 1.022 2.487-.653 4.246-2.34 6.022-.599.63-1.199 1.259-1.682 1.925l7.62-6.815"></path></svg>',
    pimark: '<svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd"><path clip-rule="evenodd" d="M1 1h16.5v11H12v5.5H6.5V23H1V1zm5.5 5.5V12H12V6.5H6.5z"></path><path d="M17.5 12H23v11h-5.5V12z"></path></svg>',
    opencode: '<svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd"><path d="M16 6H8v12h8V6zm4 16H4V2h16v20z"></path></svg>',
    copilot: '<svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd"><path d="M19.245 5.364c1.322 1.36 1.877 3.216 2.11 5.817.622 0 1.2.135 1.592.654l.73.964c.21.278.323.61.323.955v2.62c0 .339-.173.669-.453.868C20.239 19.602 16.157 21.5 12 21.5c-4.6 0-9.205-2.583-11.547-4.258-.28-.2-.452-.53-.453-.868v-2.62c0-.345.113-.679.321-.956l.73-.963c.392-.517.974-.654 1.593-.654l.029-.297c.25-2.446.81-4.213 2.082-5.52 2.461-2.54 5.71-2.851 7.146-2.864h.198c1.436.013 4.685.323 7.146 2.864zm-7.244 4.328c-.284 0-.613.016-.962.05-.123.447-.305.85-.57 1.108-1.05 1.023-2.316 1.18-2.994 1.18-.638 0-1.306-.13-1.851-.464-.516.165-1.012.403-1.044.996a65.882 65.882 0 00-.063 2.884l-.002.48c-.002.563-.005 1.126-.013 1.69.002.326.204.63.51.765 2.482 1.102 4.83 1.657 6.99 1.657 2.156 0 4.504-.555 6.985-1.657a.854.854 0 00.51-.766c.03-1.682.006-3.372-.076-5.053-.031-.596-.528-.83-1.046-.996-.546.333-1.212.464-1.85.464-.677 0-1.942-.157-2.993-1.18-.266-.258-.447-.661-.57-1.108-.32-.032-.64-.049-.96-.05zm-2.525 4.013c.539 0 .976.426.976.95v1.753c0 .525-.437.95-.976.95a.964.964 0 01-.976-.95v-1.752c0-.525.437-.951.976-.951zm5 0c.539 0 .976.426.976.95v1.753c0 .525-.437.95-.976.95a.964.964 0 01-.976-.95v-1.752c0-.525.437-.951.976-.951zM7.635 5.087c-1.05.102-1.935.438-2.385.906-.975 1.037-.765 3.668-.21 4.224.405.394 1.17.657 1.995.657h.09c.649-.013 1.785-.176 2.73-1.11.435-.41.705-1.433.675-2.47-.03-.834-.27-1.52-.63-1.813-.39-.336-1.275-.482-2.265-.394zm6.465.394c-.36.292-.6.98-.63 1.813-.03 1.037.24 2.06.675 2.47.968.957 2.136 1.104 2.776 1.11h.044c.825 0 1.59-.263 1.995-.657.555-.556.765-3.187-.21-4.224-.45-.468-1.335-.804-2.385-.906-.99-.088-1.875.058-2.265.394zM12 7.615c-.24 0-.525.015-.84.044.03.16.045.336.06.526l-.001.159a2.94 2.94 0 01-.014.25c.225-.022.425-.027.612-.028h.366c.187 0 .387.006.612.028-.015-.146-.015-.277-.015-.409.015-.19.03-.365.06-.526a9.29 9.29 0 00-.84-.044z"></path></svg>',
    qwen: '<svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd"><path d="M19.713 2.825h-5.907c0-.251-.066-.503-.196-.728L12.819.728A1.46 1.46 0 0 0 11.559 0h-1.58c-.52 0-1 .275-1.26.728l-2.42 4.19a1.45 1.45 0 0 0 0 1.453l.791 1.37c.26.448.74.727 1.26.727h11.36c.52 0 1-.275 1.26-.728l.79-1.37a1.45 1.45 0 0 0 0-1.451l-.79-1.37a1.46 1.46 0 0 0-1.26-.728zM.195 9.905l2.951 5.115a1.46 1.46 0 0 0-.531.531l-.791 1.37a1.45 1.45 0 0 0 0 1.452l.79 1.37c.26.448.74.727 1.26.727h4.84c.52 0 1-.275 1.26-.728l.79-1.37a1.45 1.45 0 0 0 0-1.451L5.086 7.083a1.46 1.46 0 0 0-1.26-.728h-1.58c-.52 0-1 .276-1.26.728l-.79 1.37a1.45 1.45 0 0 0 0 1.452m15.888 13.367 2.951-5.115c.217.125.469.196.728.196h1.582c.52 0 1-.275 1.26-.728l.79-1.37a1.45 1.45 0 0 0 0-1.451l-2.42-4.191a1.46 1.46 0 0 0-1.259-.728h-1.582c-.52 0-1 .276-1.259.728l-5.678 9.838a1.45 1.45 0 0 0 0 1.452l.79 1.37c.26.448.74.727 1.26.727h1.582c.52 0 1-.275 1.26-.728z" fill="#082dff"></path></svg>',
    kimi: '<svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd"><path d="M21.846 0a1.923 1.923 0 110 3.846H20.15a.226.226 0 01-.227-.226V1.923C19.923.861 20.784 0 21.846 0z" fill="#1783FF"></path><path d="M11.065 11.199l7.257-7.2c.137-.136.06-.41-.116-.41H14.3a.164.164 0 00-.117.051l-7.82 7.756c-.122.12-.302.013-.302-.179V3.82c0-.127-.083-.23-.185-.23H3.186c-.103 0-.186.103-.186.23V19.77c0 .128.083.23.186.23h2.69c.103 0 .186-.102.186-.23v-3.25c0-.069.025-.135.069-.178l2.424-2.406a.158.158 0 01.205-.023l6.484 4.772a7.677 7.677 0 003.453 1.283c.108.012.2-.095.2-.23v-3.06c0-.117-.07-.212-.164-.227a5.028 5.028 0 01-2.027-.807l-5.613-4.064c-.117-.078-.132-.279-.028-.381z" fill="currentColor"></path></svg>',
    codex: '<svg width="12" height="12" viewBox="0 0 24 24"><use href="#lg-mark-codex"/></svg>',
    antigravity: '<svg width="12" height="12" viewBox="0 0 24 24"><use href="#lg-mark-antigravity"/></svg>',
    spark: '<svg width="11" height="11" viewBox="0 0 12 12" fill="none"><path d="M6 1.5v9M1.5 6h9M2.9 2.9l6.2 6.2M9.1 2.9 2.9 9.1" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/></svg>',
  };
  // The marks drawn with gradients and filters, kept once on the page and drawn from there: a part
  // of the page that is hidden cannot then take them away from the rest.
  const MARKS = '<svg class="lg-marks" width="0" height="0" aria-hidden="true">'
    + '<symbol id="lg-mark-codex" viewBox="0 0 24 24"><path d="M19.503 0H4.496A4.496 4.496 0 000 4.496v15.007A4.496 4.496 0 004.496 24h15.007A4.496 4.496 0 0024 19.503V4.496A4.496 4.496 0 0019.503 0z" fill="#fff"></path><path d="M9.064 3.344a4.578 4.578 0 012.285-.312c1 .115 1.891.54 2.673 1.275.01.01.024.017.037.021a.09.09 0 00.043 0 4.55 4.55 0 013.046.275l.047.022.116.057a4.581 4.581 0 012.188 2.399c.209.51.313 1.041.315 1.595a4.24 4.24 0 01-.134 1.223.123.123 0 00.03.115c.594.607.988 1.33 1.183 2.17.289 1.425-.007 2.71-.887 3.854l-.136.166a4.548 4.548 0 01-2.201 1.388.123.123 0 00-.081.076c-.191.551-.383 1.023-.74 1.494-.9 1.187-2.222 1.846-3.711 1.838-1.187-.006-2.239-.44-3.157-1.302a.107.107 0 00-.105-.024c-.388.125-.78.143-1.204.138a4.441 4.441 0 01-1.945-.466 4.544 4.544 0 01-1.61-1.335c-.152-.202-.303-.392-.414-.617a5.81 5.81 0 01-.37-.961 4.582 4.582 0 01-.014-2.298.124.124 0 00.006-.056.085.085 0 00-.027-.048 4.467 4.467 0 01-1.034-1.651 3.896 3.896 0 01-.251-1.192 5.189 5.189 0 01.141-1.6c.337-1.112.982-1.985 1.933-2.618.212-.141.413-.251.601-.33.215-.089.43-.164.646-.227a.098.098 0 00.065-.066 4.51 4.51 0 01.829-1.615 4.535 4.535 0 011.837-1.388zm3.482 10.565a.637.637 0 000 1.272h3.636a.637.637 0 100-1.272h-3.636zM8.462 9.23a.637.637 0 00-1.106.631l1.272 2.224-1.266 2.136a.636.636 0 101.095.649l1.454-2.455a.636.636 0 00.005-.64L8.462 9.23z" fill="url(#lobe-icons-codex-_R_0_)"></path><defs><linearGradient gradientUnits="userSpaceOnUse" id="lobe-icons-codex-_R_0_" x1="12" x2="12" y1="3" y2="21"><stop stop-color="#B1A7FF"></stop><stop offset=".5" stop-color="#7A9DFF"></stop><stop offset="1" stop-color="#3941FF"></stop></linearGradient></defs></symbol>'
    + '<symbol id="lg-mark-antigravity" viewBox="0 0 24 24"><mask height="23" id="lobe-icons-antigravity-0-_R_0_" maskUnits="userSpaceOnUse" width="24" x="0" y="1"><path d="M21.751 22.607c1.34 1.005 3.35.335 1.508-1.508C17.73 15.74 18.904 1 12.037 1 5.17 1 6.342 15.74.815 21.1c-2.01 2.009.167 2.511 1.507 1.506 5.192-3.517 4.857-9.714 9.715-9.714 4.857 0 4.522 6.197 9.714 9.715z" fill="#fff"></path></mask><g mask="url(#lobe-icons-antigravity-0-_R_0_)"><g filter="url(#lobe-icons-antigravity-1-_R_0_)"><path d="M-1.018-3.992c-.408 3.591 2.686 6.89 6.91 7.37 4.225.48 7.98-2.043 8.387-5.633.408-3.59-2.686-6.89-6.91-7.37-4.225-.479-7.98 2.043-8.387 5.633z" fill="#FFE432"></path></g><g filter="url(#lobe-icons-antigravity-2-_R_0_)"><path d="M15.269 7.747c1.058 4.557 5.691 7.374 10.348 6.293 4.657-1.082 7.575-5.653 6.516-10.21-1.058-4.556-5.691-7.374-10.348-6.292-4.657 1.082-7.575 5.653-6.516 10.21z" fill="#FC413D"></path></g><g filter="url(#lobe-icons-antigravity-3-_R_0_)"><path d="M-12.443 10.804c1.338 4.703 7.36 7.11 13.453 5.378 6.092-1.733 9.947-6.95 8.61-11.652C8.282-.173 2.26-2.58-3.833-.848-9.925.884-13.78 6.1-12.443 10.804z" fill="#00B95C"></path></g><g filter="url(#lobe-icons-antigravity-4-_R_0_)"><path d="M-12.443 10.804c1.338 4.703 7.36 7.11 13.453 5.378 6.092-1.733 9.947-6.95 8.61-11.652C8.282-.173 2.26-2.58-3.833-.848-9.925.884-13.78 6.1-12.443 10.804z" fill="#00B95C"></path></g><g filter="url(#lobe-icons-antigravity-5-_R_0_)"><path d="M-7.608 14.703c3.352 3.424 9.126 3.208 12.896-.483 3.77-3.69 4.108-9.459.756-12.883C2.69-2.087-3.083-1.871-6.853 1.82c-3.77 3.69-4.108 9.458-.755 12.883z" fill="#00B95C"></path></g><g filter="url(#lobe-icons-antigravity-6-_R_0_)"><path d="M9.932 27.617c1.04 4.482 5.384 7.303 9.7 6.3 4.316-1.002 6.971-5.448 5.93-9.93-1.04-4.483-5.384-7.304-9.7-6.301-4.316 1.002-6.971 5.448-5.93 9.93z" fill="#3186FF"></path></g><g filter="url(#lobe-icons-antigravity-7-_R_0_)"><path d="M2.572-8.185C.392-3.329 2.778 2.472 7.9 4.771c5.122 2.3 11.042.227 13.222-4.63 2.18-4.855-.205-10.656-5.327-12.955-5.122-2.3-11.042-.227-13.222 4.63z" fill="#FBBC04"></path></g><g filter="url(#lobe-icons-antigravity-8-_R_0_)"><path d="M-3.267 38.686c-5.277-2.072 3.742-19.117 5.984-24.83 2.243-5.712 8.34-8.664 13.616-6.592 5.278 2.071 11.533 13.482 9.29 19.195-2.242 5.713-23.613 14.298-28.89 12.227z" fill="#3186FF"></path></g><g filter="url(#lobe-icons-antigravity-9-_R_0_)"><path d="M28.71 17.471c-1.413 1.649-5.1.808-8.236-1.878-3.135-2.687-4.531-6.201-3.118-7.85 1.412-1.649 5.1-.808 8.235 1.878s4.532 6.2 3.119 7.85z" fill="#749BFF"></path></g><g filter="url(#lobe-icons-antigravity-10-_R_0_)"><path d="M18.163 9.077c5.81 3.93 12.502 4.19 14.946.577 2.443-3.612-.287-9.727-6.098-13.658-5.81-3.931-12.502-4.19-14.946-.577-2.443 3.612.287 9.727 6.098 13.658z" fill="#FC413D"></path></g><g filter="url(#lobe-icons-antigravity-11-_R_0_)"><path d="M-.915 2.684c-1.44 3.473-.97 6.967 1.05 7.804 2.02.837 4.824-1.3 6.264-4.772 1.44-3.473.97-6.967-1.05-7.804-2.02-.837-4.824 1.3-6.264 4.772z" fill="#FFEE48"></path></g></g><defs><filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="17.587" id="lobe-icons-antigravity-1-_R_0_" width="19.838" x="-3.288" y="-11.917"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur result="effect1_foregroundBlur_977_115" stdDeviation="1.117"></feGaussianBlur></filter><filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="38.565" id="lobe-icons-antigravity-2-_R_0_" width="38.9" x="4.251" y="-13.493"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur result="effect1_foregroundBlur_977_115" stdDeviation="5.4"></feGaussianBlur></filter><filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="36.517" id="lobe-icons-antigravity-3-_R_0_" width="40.955" x="-21.889" y="-10.592"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur result="effect1_foregroundBlur_977_115" stdDeviation="4.591"></feGaussianBlur></filter><filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="36.517" id="lobe-icons-antigravity-4-_R_0_" width="40.955" x="-21.889" y="-10.592"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur result="effect1_foregroundBlur_977_115" stdDeviation="4.591"></feGaussianBlur></filter><filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="36.595" id="lobe-icons-antigravity-5-_R_0_" width="36.632" x="-19.099" y="-10.278"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur result="effect1_foregroundBlur_977_115" stdDeviation="4.591"></feGaussianBlur></filter><filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="34.087" id="lobe-icons-antigravity-6-_R_0_" width="33.533" x=".981" y="8.758"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur result="effect1_foregroundBlur_977_115" stdDeviation="4.363"></feGaussianBlur></filter><filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="35.276" id="lobe-icons-antigravity-7-_R_0_" width="35.978" x="-6.143" y="-21.659"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur result="effect1_foregroundBlur_977_115" stdDeviation="3.954"></feGaussianBlur></filter><filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="46.523" id="lobe-icons-antigravity-8-_R_0_" width="45.114" x="-11.96" y="-.46"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur result="effect1_foregroundBlur_977_115" stdDeviation="3.531"></feGaussianBlur></filter><filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="24.054" id="lobe-icons-antigravity-9-_R_0_" width="25.094" x="10.485" y=".58"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur result="effect1_foregroundBlur_977_115" stdDeviation="3.159"></feGaussianBlur></filter><filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="30.007" id="lobe-icons-antigravity-10-_R_0_" width="33.508" x="5.833" y="-12.467"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur result="effect1_foregroundBlur_977_115" stdDeviation="2.669"></feGaussianBlur></filter><filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="26.151" id="lobe-icons-antigravity-11-_R_0_" width="22.194" x="-8.355" y="-8.876"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur result="effect1_foregroundBlur_977_115" stdDeviation="3.303"></feGaussianBlur></filter></defs></symbol>'
    + '</svg>';
  document.body.insertAdjacentHTML("beforeend", MARKS);
  const HAT = (w = 11) => `<svg class="hat" width="${w}" height="${w}" viewBox="0 0 12 12" aria-hidden="true"><path d="M2 10.2C3 7 4.6 3.6 7.4 1.6c.9-.6 2 .1 1.6 1.1L7.2 6.4 9.6 10.2z" fill="${C.copper}"/><rect x="0.6" y="9.4" width="10.8" height="2" rx="1" fill="${C.copper}"/></svg>`;
  const MARK = `<svg width="16" height="16" viewBox="0 0 18 18" fill="none" aria-hidden="true"><path d="M3 14.5 9 2.5l6 12" stroke="${C.copper}" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round"/><path d="M2 14.5h14" stroke="${C.copper}" stroke-width="2.2" stroke-linecap="round"/></svg>`;

  // What each kind of agent can do, as Lillignode's table of abilities says: set from each state read.
  let kinds = [];
  const useKinds = (k) => { if (Array.isArray(k)) kinds = k; };
  const kindNamed = (name) => kinds.find((k) => k.name === name) || kinds.find((k) => k.name === "program") || { name: "program", shape: "spark", questions: true, model: { at_start: false, names: [], live: null, resumes: false }, inventory: [] };
  const kindOf = (a) => kindNamed(a.kind_name);
  // Every row, in the table's order, the plain program's last.
  const kindList = () => kinds;
  // The program's sign, from its row: its maker's mark, or a shape.
  const progOf = (a) => kindOf(a).shape;
  const progOfName = (name) => kindNamed(name).shape;
  // The program a command line runs, by its file's name (quoted or not), not by a name it was given:
  // its file, and the row whose program it is, if any.
  const runsOf = (runs) => {
    const first = (runs || "").match(/^\s*("[^"]+"|\S+)/);
    const file = first ? first[1].replace(/"/g, "").split(/[\\/]/).pop() : "";
    const stem = file.replace(/\.[a-z0-9]+$/i, "").toLowerCase();
    return { file, row: stem ? kinds.find((k) => k.command && k.command === stem) || null : null };
  };
  const progOfRuns = (runs) => { const { file, row } = runsOf(runs); return file ? (row ? row.shape : "spark") : null; };
  function stateOf(a) {
    if (!a.running) return a.state === "not-started" ? "stop" : "exit";
    return { "needs-you": "need", working: "work", done: "done", idle: "idle", starting: "start", error: "stop", "usage-limit": "stop", unknown: "unknown" }[a.state] || "unknown";
  }
  // A seat's model in words: the one source for the header, the hub and the Agents view. As read, by
  // the name people use; while it starts, "starting"; else "model not read" and the engine's why.
  function modelWord(a, withWhy) {
    if (a.model) return a.model_name || a.model;
    if (!a.running) return "";
    if (a.state === "starting" || (kindOf(a).banner && !a.agent_version)) return "starting";
    return "model not read" + (withWhy !== false && a.model_why ? ": " + a.model_why : "");
  }

  // ---------- motion: from where it was to where it goes ----------
  // The page and the hub move by one set of lengths and curves, named in tokens.css and read here.
  // A part shown fades in and rises a little into its place. A part taken off fades out where it was,
  // quicker than anything comes, and nothing in it can be pressed. A part the change moved slides from
  // where it was. Only opacity and a transform play, so nothing else is pushed while they do. Under
  // reduced motion nothing plays and every change happens at once.
  //
  //   flow.on()                     whether motion plays here and now
  //   flow.enter(el, rise, length)  fade `el` in, rising unless `rise` is false
  //   flow.places(box)              where each child of `box` is, before a change
  //   flow.leave(el, box, was)      fade out a child taken off `box`, where `places` saw it
  //   flow.move(el, was)            slide `el` from where `places` saw it to where it is now
  //   flow.over(el)                 fade a sheet in and out as its `hidden` changes
  //   flow.views(parts, watch)      fade in whichever of `parts` comes into view
  //
  // Each motion is a Web Animation whose id starts with "flow-", so a check can tell them from the rest.
  const flow = (() => {
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const root = () => getComputedStyle(document.documentElement);
    // A length or curve token's value: "220ms" as 220, a curve as written.
    const ms = (name) => parseFloat(root().getPropertyValue(name)) || 0;
    const curve = (name) => root().getPropertyValue(name).trim() || "ease";
    const on = () => !reduced.matches && typeof Element.prototype.animate === "function";
    // Plays `frames` on `el` for the length token `len` on the curve token `ease`, or nothing when motion is off.
    const play = (el, frames, len, ease, id, more) => {
      if (!on() || !el.isConnected) return null;
      const a = el.animate(frames, Object.assign({ duration: ms(len), easing: curve(ease) }, more || {}));
      a.id = id;
      return a;
    };
    // An element made a ghost: no one finds it, presses it or reads it while it fades.
    const unname = (el) => {
      delete el.kept;
      for (const e of [el, ...el.querySelectorAll("[id],[data-id]")]) { e.removeAttribute("id"); e.removeAttribute("data-id"); }
      el.inert = true; el.setAttribute("aria-hidden", "true"); el.classList.add("flow-gone");
    };
    const api = { on, ms };
    // A part shown: it fades in, rising by --rise unless `rise` is false, for the length token `len`,
    // after `wait` ms (hidden meanwhile).
    api.enter = (el, rise = true, len = "--d-enter", wait = 0) =>
      play(el, [{ opacity: 0, transform: rise ? "translateY(" + ms("--rise") + "px)" : "none" }, { opacity: 1, transform: "none" }], len, "--ease", "flow-enter", { delay: wait, fill: "backwards" });
    // Where each part of `box` is now, to leave in place or to slide from after a change.
    api.places = (box) => {
      // Places are read against the box itself, so a part left behind is put back exactly there.
      if (getComputedStyle(box).position === "static") box.style.position = "relative";
      return new Map([...box.children].map((c) => [c, { top: c.offsetTop, left: c.offsetLeft, width: c.offsetWidth, height: c.offsetHeight, at: c.getBoundingClientRect() }]));
    };
    // A part taken off `box`, faded out where it was (from `places`), then gone.
    api.leave = (el, box, was) => {
      if (!on() || !was || !was.height) return false;
      unname(el);
      Object.assign(el.style, { position: "absolute", top: was.top + "px", left: was.left + "px", width: was.width + "px", height: was.height + "px", margin: "0", pointerEvents: "none", zIndex: "0" });
      box.append(el);
      const a = play(el, [{ opacity: 1 }, { opacity: 0, transform: "translateY(" + -ms("--rise") / 2 + "px)" }], "--d-leave", "--ease-out", "flow-leave", { fill: "forwards" });
      if (!a) { el.remove(); return false; }
      a.onfinish = a.oncancel = () => el.remove();
      return true;
    };
    // A part the change moved: it slides from where it was, added to any motion of its own, after `wait`
    // ms held where it was. Its box's drawn size over its laid-out size is the page's zoom, which the
    // slide is measured in.
    api.move = (el, was, wait = 0) => {
      if (!was) return null;
      const box = el.parentElement, scale = box.offsetHeight ? box.getBoundingClientRect().height / box.offsetHeight : 1;
      const now = el.getBoundingClientRect(), dx = (was.at.left - now.left) / scale, dy = (was.at.top - now.top) / scale;
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1) return null;
      return play(el, [{ transform: "translate(" + dx + "px," + dy + "px)" }, { transform: "none" }], "--d-move", "--ease-move", "flow-move", { composite: "add", delay: wait, fill: "backwards" });
    };
    // Something over the page (a sheet, a record): its ground fades in and the sheet rises into place; when
    // it is put away it is gone at once for the keyboard and the page, and a copy of it fades out.
    api.over = (el, sheet = ".sheet") => {
      let shown = !el.hidden;
      new MutationObserver(() => {
        if (el.hidden === !shown) return;
        shown = !el.hidden;
        if (shown) {
          play(el, [{ opacity: 0 }, { opacity: 1 }], "--d-enter", "--ease", "flow-over");
          const s = el.querySelector(sheet);
          if (s) play(s, [{ opacity: 0, transform: "translateY(" + ms("--rise") * 2 + "px) scale(.985)" }, { opacity: 1, transform: "none" }], "--d-enter", "--ease", "flow-over");
        } else if (on()) {
          const copy = el.cloneNode(true);
          copy.hidden = false; unname(copy); copy.style.pointerEvents = "none";
          document.body.append(copy);
          const a = play(copy, [{ opacity: 1 }, { opacity: 0 }], "--d-leave", "--ease-out", "flow-over-out", { fill: "forwards" });
          if (a) a.onfinish = a.oncancel = () => copy.remove(); else copy.remove();
        }
      }).observe(el, { attributes: true, attributeFilter: ["hidden"] });
    };
    // Parts of a page that take each other's place (Home and a project; on a phone the list, an agent and
    // the Board): the one that comes into view fades in. `parts` are read after every change of what shows.
    api.views = (parts, watch) => {
      const seen = new Set(parts().filter((e) => e.getClientRects().length));
      const look = () => {
        for (const e of parts()) {
          const showing = !!e.getClientRects().length;
          if (showing && !seen.has(e)) { seen.add(e); api.enter(e, false, "--d-swap"); }
          else if (!showing) seen.delete(e);
        }
      };
      const ob = new MutationObserver(look);
      for (const w of watch) ob.observe(w, { attributes: true, attributeFilter: ["class", "hidden"] });
      matchMedia("(max-width: 767px)").addEventListener("change", look);
    };
    return api;
  })();

  // ---------- keeping elements across a redraw ----------
  // The agent list's way, for any part of either page: a redraw makes its elements as before, then
  // keep() puts them in `box`, and where one would be drawn as the element already there is drawn, the
  // one there stays, with its keyboard, its typed text and anything turning in it. An element is matched
  // by its data-id, else by `el.keep` (set where it is made), else by how it is drawn. One with a `keep`
  // that differs is not replaced: it takes the new one's attributes, and its insides are kept the same
  // way. Anything else that differs is replaced whole, so a button never keeps another button's action.
  // `el.keepData` is added to how an element is drawn: the data its buttons act on. `dropped` hears of
  // every element taken off the page or not used. A box with `flow` set moves as flow() says: `gone`, a
  // part with a name of its own that no longer is drawn fades out where it was; `enter`, a part with a new
  // name fades in; `move`, a part kept that the change put elsewhere slides there. Parts drawn alike but
  // with other words (an age, a count) change in place, with no motion.
  const drawnAs = (n) => (n.nodeType === 1 ? n.outerHTML + (n.keepData || "") : "#" + n.nodeType + n.data);
  const typedIn = (n) => (n.nodeType !== 1 ? "" : [...(n.matches("input,textarea,select") ? [n] : []), ...n.querySelectorAll("input,textarea,select")]
    .map((x) => (x.type === "checkbox" || x.type === "radio" ? String(x.checked) : x.value)).join("\u0001"));
  const keyOf = (n) => (n.nodeType !== 1 ? null : n.keep != null ? "k:" + n.keep : n.dataset && n.dataset.id ? "i:" + n.dataset.id : null);
  function keep(box, kids, dropped) {
    const fl = box.flow && flow.on() ? box.flow : null;
    const named = (k) => k && !k.startsWith("h:");
    const was = fl ? flow.places(box) : null;
    const before = new Set(fl ? [...box.children].filter((c) => c.kept).map((c) => c.kept.key) : []);
    const old = new Map();
    for (const c of box.childNodes) if (c.kept) old.set(c.kept.key, c);
    const used = new Set(), count = new Map();
    const out = kids.filter((n) => n != null).map((n) => {
      // Already here and kept by its maker (the header's buttons).
      if (n.kept && n.parentNode === box && !used.has(n)) { used.add(n); return n; }
      const drawn = drawnAs(n), typed = typedIn(n);
      const k = keyOf(n) || "h:" + drawn, nth = count.get(k) || 0; count.set(k, nth + 1);
      const key = k + "#" + nth, o = old.get(key);
      if (o && !used.has(o)) {
        if (o.kept.drawn === drawn && typedIn(o) === typed) { used.add(o); if (dropped) dropped(n); return o; }
        if (n.keep != null && o.nodeName === n.nodeName) {
          for (const at of [...o.attributes]) if (!n.hasAttribute(at.name)) o.removeAttribute(at.name);
          for (const at of [...n.attributes]) if (o.getAttribute(at.name) !== at.value) o.setAttribute(at.name, at.value);
          if (n.flow) o.flow = n.flow;
          keep(o, [...n.childNodes], dropped);
          o.kept = { key, drawn }; o.keepData = n.keepData; used.add(o); return o;
        }
      }
      n.kept = { key, drawn }; used.add(n);
      // Its insides are marked too, so the next redraw can keep them.
      if (n.keep != null) keep(n, [...n.childNodes], dropped);
      return n;
    });
    // What is not kept goes first, so a kept part is never moved: moving it would start its motion again.
    const stays = new Set(out), after = new Set(out.map((n) => n.kept && n.kept.key));
    const ghosts = [];
    for (const gone of [...box.childNodes]) if (!stays.has(gone)) {
      const k = gone.kept && gone.kept.key;
      if (fl && fl.gone && gone.nodeType === 1 && named(k) && !after.has(k) && !gone.classList.contains("flow-gone")) ghosts.push(gone);
      gone.remove(); if (dropped) dropped(gone);
    }
    out.forEach((n, i) => { if (box.childNodes[i] !== n) box.insertBefore(n, box.childNodes[i] || null); });
    if (!fl) return;
    // In turn, so nothing is drawn over anything else: what goes fades out where it was, then what stays
    // slides into the room it left, then what is new fades in where the slides have made room.
    const left = ghosts.filter((g) => flow.leave(g, box, was.get(g))).length;
    const moved = fl.move ? out.filter((n) => was.has(n) && flow.move(n, was.get(n), left ? flow.ms("--d-leave") : 0)).length : 0;
    const wait = (left ? flow.ms("--d-leave") : 0) + (moved ? flow.ms("--d-move") / 2 : 0);
    if (fl.enter && before.size) for (const n of out) if (n.nodeType === 1 && !was.has(n) && named(n.kept.key) && !before.has(n.kept.key)) flow.enter(n, true, "--d-enter", wait);
  }
  // ---------- signing in to an agent ----------
  // The agent's own sign-in, started by a press here and finished on its maker's page in the browser.
  // Lillignode sees none of it: this shows only where it stands, and that agent's own word on whether it
  // is signed in. A code to paste back goes in the agent's own screen, never in a box here.
  // `k.own_screen`: an agent that signs in on its own screen only.
  // `o`: the page's token (none: the settings keep signing in off the page); `own`, the way to the
  // agent's own screen, if there is one; `tiny` buttons; `redraw`, and `changed` to read and draw again.
  // Why a press started nothing is said in its place, until the next press or until that sign-in moves on.
  const signedOut = (k) => !!k && k.found && k.sign_in === "not signed in";
  const asking = new Set(), refused = new Map();
  // The button the keyboard was on when a redraw began. One change can draw a place more than once, and
  // the first drawing takes the button away: the last drawing is the one that has to give it back.
  let held = null;
  function signIn(k, o) {
    const el = (tag, cls, words) => { const e = document.createElement(tag); e.className = cls; e.textContent = words; return e; };
    const box = el("div", "signin", ""); box.keep = "signin:" + k.name; box.setAttribute("role", "group"); box.setAttribute("aria-label", "Sign in to " + k.name);
    const at = asking.has(k.name) ? "starting" : k.signing_in;
    const post = (action) => fetch("signin", { method: "POST", cache: "no-store", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ token: o.token, agent: k.name, action }), signal: AbortSignal.timeout(30000) })
      .then((r) => (r.ok ? null : r.text())).catch(() => "No answer from Lillignode, so it is not known whether that reached " + k.name + ". Look again in a moment.")
      .then((why) => { asking.delete(k.name); if (why) refused.set(k.name, { why, at: k.signing_in }); return o.changed(); });
    const button = (words, kind, act, name) => { const b = el("button", "btn " + kind + (o.tiny ? " tiny" : ""), words); b.type = "button"; if (name) b.setAttribute("aria-label", name); b.addEventListener("click", act); return b; };
    const start = () => { if (asking.has(k.name)) return; asking.add(k.name); refused.delete(k.name); o.redraw(); post("start"); };
    // A redraw does not take the keyboard away from someone using these buttons.
    const on = document.activeElement, from = on && on.closest(".signin");
    if (from) { held = { keep: from.keep, words: on.textContent }; queueMicrotask(() => { held = null; }); }
    const kept = held && held.keep === box.keep && held.words;
    if (kept) queueMicrotask(() => {
      const now = document.activeElement;
      if (!box.isConnected || (now && now !== document.body)) return;
      const all = [...box.querySelectorAll("button")], b = all.find((x) => x.textContent === kept) || all[0];
      if (b) b.focus({ preventScroll: true });
    });
    const ownScreen = (act) => button("Use its own screen", "qui", act);
    if (!o.token || k.own_screen) {
      box.append(el("p", "d", "Sign in to " + k.name + (o.own ? " on its own screen" : " in a terminal") + "; this page sees it by itself once you have."));
      if (o.own) { const acts = el("div", "acts", ""); acts.append(ownScreen(o.own)); box.append(acts); }
      return box;
    }
    const no = refused.get(k.name), stale = no && no.at !== k.signing_in;
    if (stale) refused.delete(k.name);
    const words = (no && !stale && no.why) || {
      starting: "Starting " + k.name + "'s own sign-in…",
      waiting: "Waiting for you in the browser. Finish on " + k.name + "'s own page; this changes by itself.",
      "not-finished": "That sign-in did not finish: " + k.name + " still says it is not signed in.",
      unsaid: "That sign-in ended, and " + k.name + " did not say whether it worked. This page asks it again by itself.",
      cancelled: "Cancelled. Nothing waits in the browser any more; close its page there.",
      "timed-out": "Nobody finished that sign-in in ten minutes, so it was ended.",
    }[at] || "Opens " + k.name + "'s own page in your browser. Lillignode sees no password, key or code.";
    const say = el("p", "d", words); say.setAttribute("role", "status");
    const acts = el("div", "acts", ""), waits = at === "waiting";
    if (waits || at === "starting") acts.append(button("Cancel", "sec", () => post("cancel"), "Cancel signing in to " + k.name));
    else acts.append(button(at === "not-finished" || at === "timed-out" || at === "unsaid" ? "Try again" : "Sign in", "sec", start, "Sign in to " + k.name));
    if (o.own && at !== "starting" && at !== "idle") {
      acts.append(ownScreen(() => (waits ? post("cancel") : Promise.resolve()).then(o.own)));
      box.append(say, acts, el("p", "d", (waits ? "No page opened, or it shows a code to paste?" : "Did its page show a code to paste?") + " That goes in " + k.name + "'s own screen, not here."));
    } else box.append(say, acts);
    return box;
  }
  // How soon to ask again where the sign-ins stand, in milliseconds; 0 while every agent is signed in.
  const signInEvery = (kinds) => ((kinds || []).some((k) => k.signing_in === "waiting" || k.signing_in === "starting") ? 1500 : (kinds || []).some(signedOut) ? 4000 : 0);
  // The agents that said they were not signed in before, and now are.
  const newlyIn = (was, now) => (now || []).filter((k) => k.found && k.sign_in && !signedOut(k) && signedOut((was || []).find((x) => x.name === k.name))).map((k) => k.name);
  return { signedOut, signIn, signInEvery, newlyIn, C, SIGN, WORD, PROG, HAT, MARK, progOf, progOfRuns, progOfName, stateOf, useKinds, kindOf, kindNamed, kindList, runsOf, modelWord, keep, flow };
})();
