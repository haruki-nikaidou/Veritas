// Carbon's styles, which the `carbon()` Vite plugin rewrites, the IBM Plex
// weights Carbon uses, served from this origin, and the few rules where the
// apps differ from Carbon. An app's root layout imports this module once.
import 'carbon-components-svelte/css/all.css';
import '@fontsource/ibm-plex-sans/300.css';
import '@fontsource/ibm-plex-sans/400.css';
import '@fontsource/ibm-plex-sans/400-italic.css';
import '@fontsource/ibm-plex-sans/600.css';
import '@fontsource/ibm-plex-mono/400.css';
import './overrides.css';
