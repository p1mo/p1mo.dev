class AppIconElement extends HTMLElement {  

    ui_name   = "home";
    ui_size   = "24px";
    ui_color  = "fill";
    ui_parser = new DOMParser();

    constructor() {
        super();
        this.attachShadow({ mode: 'open' });
    }

    connectedCallback() {
        this.ui_name = this.getAttribute('name') || this.ui_name;
        this.ui_size = this.getAttribute('size') || this.ui_size;
        this.ui_color = this.getAttribute('color') || this.ui_color;
        this.classList.add("app-icon");
        this.icon(this.ui_name);
    }

    // An icon that was loaded before is drawn at once: every link reloads the page, and an icon that is fetched again
    // would be missing in the first frame.
    icon(name: string) {
        const cached = this.cached(name);
        if (cached) this.draw(cached);
        else void this.fetchSVG(name).then((icon) => this.draw(icon));
    }

    draw(icon: string) {
        const svg = this.ui_parser.parseFromString(icon, "image/svg+xml");

        this.style.width = this.ui_size + " !important";
        this.style.height = this.ui_size + " !important";
        this.setAttribute("width", this.ui_size);
        this.setAttribute("height", this.ui_size);
        
        svg.documentElement.style.width = "100%";
        svg.documentElement.style.height = "100%";
        svg.documentElement.setAttribute("width", "100%");
        svg.documentElement.setAttribute("height", "100%");

        if (this.ui_color === "fill") {
            svg.documentElement.style.fill   = "currentColor";
            svg.documentElement.style.stroke = "transparent";
        } else if (this.ui_color === "stroke") {
            svg.documentElement.style.fill   = "transparent";
            svg.documentElement.style.stroke = "currentColor";
        }

        if (this.shadowRoot !== null){
            this.shadowRoot.innerHTML  = svg.documentElement.outerHTML;
        }
        
    }

    cached(name: string): string | null {
        try {
            return sessionStorage.getItem(`icon:${name}`);
        } catch {
            return null;
        }
    }

    async fetchSVG(name: string) {
        const req = await fetch(`/icons/${name}.svg`);
        const icon = await req.text();
        try {
            if (req.ok) sessionStorage.setItem(`icon:${name}`, icon);
        } catch {
            // private mode or full: the icon is fetched again on the next page
        }
        return icon;
    }

}
  
customElements.define("app-icon", AppIconElement);