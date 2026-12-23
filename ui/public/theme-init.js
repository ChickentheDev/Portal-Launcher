// Runs before first paint to avoid a flash of the wrong theme.
// Kept in sync with ui/src/theme.ts (same storage key and resolution rules).
(function () {
  var pref = "system";
  try {
    var stored = localStorage.getItem("portal-launcher.theme");
    if (stored === "dark" || stored === "light" || stored === "system") pref = stored;
  } catch (e) {}
  var dark = true;
  try {
    dark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  } catch (e) {}
  var theme = pref === "system" ? (dark ? "dark" : "light") : pref;
  var root = document.documentElement;
  root.setAttribute("data-theme", theme);
  root.style.colorScheme = theme;
})();
