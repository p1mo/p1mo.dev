import { Button } from "@vemox/vanilla-ui/button";
import { PasswordInput } from "@vemox/vanilla-ui/password-input";

import "@vemox/vanilla-ui/styles/base.css";
import "@vemox/vanilla-ui/button/styles.css";
import "@vemox/vanilla-ui/password-input/styles.css";

import "../components/icons.ts";
import "./themes.ts";

const fields = document.querySelector<HTMLElement>(".login .fields");

if (fields) {
    const key = PasswordInput({ label: "API key", name: "key", required: true, autocomplete: "current-password" });
    fields.append(key, Button({ label: "Sign in", type: "submit" }));
    key.focus({ preventScroll: true });
}

requestAnimationFrame(() => {
    document.documentElement.dataset.ready = "";
});
