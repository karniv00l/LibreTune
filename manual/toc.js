// Populate the sidebar
//
// This is a script, and not included directly in the page, to control the total size of the book.
// The TOC contains an entry for each page, so if each page includes a copy of the TOC,
// the total size of the page becomes O(n**2).
class MDBookSidebarScrollbox extends HTMLElement {
    constructor() {
        super();
    }
    connectedCallback() {
        this.innerHTML = '<ol class="chapter"><li class="chapter-item expanded affix "><a href="introduction.html">Introduction</a></li><li class="chapter-item expanded affix "><li class="part-title">Getting Started</li><li class="chapter-item expanded "><a href="getting-started/installation.html">Installation</a></li><li class="chapter-item expanded "><a href="getting-started/start-here.html">Start Here</a></li><li class="chapter-item expanded "><a href="getting-started/first-project.html">Your First Project</a></li><li class="chapter-item expanded "><a href="getting-started/connecting.html">Connecting to Your ECU</a></li><li class="chapter-item expanded "><a href="getting-started/finding-your-way.html">Finding Your Way</a></li><li class="chapter-item expanded affix "><li class="part-title">Tuning</li><li class="chapter-item expanded "><a href="tuning/tables.html">Tables</a></li><li class="chapter-item expanded "><a href="tuning/curves.html">Curves</a></li><li class="chapter-item expanded "><a href="tuning/ecu-settings.html">ECU Settings</a></li><li class="chapter-item expanded "><a href="tuning/burning.html">Burning</a></li><li class="chapter-item expanded "><a href="tuning/base-map.html">Base Map</a></li><li class="chapter-item expanded "><a href="tuning/calibration.html">Sensor Calibration</a></li><li class="chapter-item expanded affix "><li class="part-title">AutoTune</li><li class="chapter-item expanded "><a href="autotune/autotune.html">AutoTune</a><a class="toggle"><div>❱</div></a></li><li><ol class="section"><li class="chapter-item "><a href="autotune/setup.html">Set-up and Filters</a></li><li class="chapter-item "><a href="autotune/review.html">Reviewing the Changes</a></li><li class="chapter-item "><a href="autotune/from-a-log.html">AutoTune from a Log</a></li><li class="chapter-item "><a href="autotune/delay-test.html">AFR Delay Test</a></li></ol></li><li class="chapter-item expanded "><li class="part-title">Watching and Logging</li><li class="chapter-item expanded "><a href="watching/dashboards.html">Dashboards</a></li><li class="chapter-item expanded "><a href="watching/logging.html">Logging</a></li><li class="chapter-item expanded "><a href="watching/reading-a-log.html">Reading a Log</a></li><li class="chapter-item expanded "><a href="watching/math-channels.html">Math Channels</a></li><li class="chapter-item expanded affix "><li class="part-title">Your Tune&#39;s Files</li><li class="chapter-item expanded "><a href="tune/history.html">History and Checkpoints</a></li><li class="chapter-item expanded "><a href="tune/files.html">Loading and Exporting</a></li><li class="chapter-item expanded "><a href="tune/comparing.html">Comparing</a></li><li class="chapter-item expanded "><a href="tune/importing.html">Importing a TS Project</a></li><li class="chapter-item expanded affix "><li class="part-title">Tools</li><li class="chapter-item expanded "><a href="tools/trigger.html">Trigger Loggers</a></li><li class="chapter-item expanded "><a href="tools/links.html">CAN Traffic and Data Link</a></li><li class="chapter-item expanded "><a href="tools/console.html">ECU Console</a></li><li class="chapter-item expanded "><a href="tools/lua.html">Lua Scripts</a></li><li class="chapter-item expanded "><a href="tools/dyno.html">Dyno Runs</a></li><li class="chapter-item expanded "><a href="tools/firmware.html">Firmware</a></li><li class="chapter-item expanded "><a href="tools/plugins.html">Plugins</a></li><li class="chapter-item expanded affix "><li class="part-title">AI Assistant</li><li class="chapter-item expanded "><a href="assistant/assistant.html">AI Assistant</a></li><li class="chapter-item expanded "><a href="assistant/mcp-server.html">MCP Server</a></li><li class="chapter-item expanded affix "><li class="part-title">Reference</li><li class="chapter-item expanded "><a href="reference/settings.html">Settings</a></li><li class="chapter-item expanded "><a href="reference/shortcuts.html">Keyboard Shortcuts</a></li><li class="chapter-item expanded "><a href="reference/supported-ecus.html">Supported ECUs</a></li><li class="chapter-item expanded "><a href="reference/troubleshooting.html">Troubleshooting</a></li></ol>';
        // Set the current, active page, and reveal it if it's hidden
        let current_page = document.location.href.toString().split("#")[0].split("?")[0];
        if (current_page.endsWith("/")) {
            current_page += "index.html";
        }
        var links = Array.prototype.slice.call(this.querySelectorAll("a"));
        var l = links.length;
        for (var i = 0; i < l; ++i) {
            var link = links[i];
            var href = link.getAttribute("href");
            if (href && !href.startsWith("#") && !/^(?:[a-z+]+:)?\/\//.test(href)) {
                link.href = path_to_root + href;
            }
            // The "index" page is supposed to alias the first chapter in the book.
            if (link.href === current_page || (i === 0 && path_to_root === "" && current_page.endsWith("/index.html"))) {
                link.classList.add("active");
                var parent = link.parentElement;
                if (parent && parent.classList.contains("chapter-item")) {
                    parent.classList.add("expanded");
                }
                while (parent) {
                    if (parent.tagName === "LI" && parent.previousElementSibling) {
                        if (parent.previousElementSibling.classList.contains("chapter-item")) {
                            parent.previousElementSibling.classList.add("expanded");
                        }
                    }
                    parent = parent.parentElement;
                }
            }
        }
        // Track and set sidebar scroll position
        this.addEventListener('click', function(e) {
            if (e.target.tagName === 'A') {
                sessionStorage.setItem('sidebar-scroll', this.scrollTop);
            }
        }, { passive: true });
        var sidebarScrollTop = sessionStorage.getItem('sidebar-scroll');
        sessionStorage.removeItem('sidebar-scroll');
        if (sidebarScrollTop) {
            // preserve sidebar scroll position when navigating via links within sidebar
            this.scrollTop = sidebarScrollTop;
        } else {
            // scroll sidebar to current active section when navigating via "next/previous chapter" buttons
            var activeSection = document.querySelector('#sidebar .active');
            if (activeSection) {
                activeSection.scrollIntoView({ block: 'center' });
            }
        }
        // Toggle buttons
        var sidebarAnchorToggles = document.querySelectorAll('#sidebar a.toggle');
        function toggleSection(ev) {
            ev.currentTarget.parentElement.classList.toggle('expanded');
        }
        Array.from(sidebarAnchorToggles).forEach(function (el) {
            el.addEventListener('click', toggleSection);
        });
    }
}
window.customElements.define("mdbook-sidebar-scrollbox", MDBookSidebarScrollbox);
