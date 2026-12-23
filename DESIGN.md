---
name: Thumper
description: A personal dashboard for Google Health access and agent keys.
colors:
  canvas: "#000"
  ink: "#f0f3ff"
  dim: "#a4abc2"
  surface: "#10121a"
  line: "#242734"
  lime: "#c2fb48"
  mint: "#40e4cb"
  periwinkle: "#82a9ff"
  accent: "#81bcff"
  alert: "#ffac98"
  control: "#1b1e2a"
  control-hover: "#292e40"
  primary-ink: "#111607"
  lime-hover: "#d6ff87"
  danger: "#2c1917"
  selected: "#222637"
typography:
  headline:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Helvetica Neue", Arial, sans-serif'
    fontSize: "clamp(32px, 3.2vw, 43px)"
    fontWeight: 500
    lineHeight: 1.15
    letterSpacing: "-.04em"
  title:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Helvetica Neue", Arial, sans-serif'
    fontSize: "26px"
    fontWeight: 500
    lineHeight: 1.15
    letterSpacing: "-.04em"
  body:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Helvetica Neue", Arial, sans-serif'
    fontSize: "16px"
    fontWeight: 400
    lineHeight: 1.55
    letterSpacing: "-.016em"
  code:
    fontFamily: 'ui-monospace, "SFMono-Regular", monospace'
    fontSize: "14px"
    lineHeight: 1.55
    letterSpacing: "-.035em"
rounded: {field: "13px", pill: "50px", circle: "50%"}
spacing: {tight: "8px", row: "12px", section: "20px"}
components:
  button-primary: {backgroundColor: "{colors.lime}", textColor: "{colors.primary-ink}", rounded: "{rounded.pill}", padding: "11px 19px"}
  button-primary-hover: {backgroundColor: "{colors.lime-hover}", textColor: "#050900"}
  button-secondary: {backgroundColor: "{colors.control}", textColor: "{colors.ink}", rounded: "{rounded.pill}", padding: "11px 19px"}
  button-secondary-hover: {backgroundColor: "{colors.control-hover}"}
  button-danger: {backgroundColor: "{colors.danger}", textColor: "{colors.alert}", rounded: "{rounded.pill}"}
  button-quiet: {textColor: "{colors.dim}", padding: "6px 0 6px 10px"}
  field: {backgroundColor: "{colors.surface}", textColor: "{colors.ink}", rounded: "{rounded.field}", padding: "12px 14px"}
  nav-current: {backgroundColor: "{colors.selected}", textColor: "{colors.ink}"}
  agent-icon: {backgroundColor: "{colors.surface}", rounded: "{rounded.circle}", size: "44px"}
---

# Thumper design system

## Overview

**Creative North Star — “Personal connections directory”**

The owner can see which keys have made a request and open the corresponding agent row to manage access. A branching signal and a plain list describe the same connections.

Thin lines on black keep each entry distinct. Pale names lead each row, with the agent type and last request underneath. Setup uses the same labels and controls in a single reading column.

**Key characteristics**

- One branch per issued key on the linked dashboard.
- Visible status text beside each connection.
- Expandable rows with setup and revocation controls.

## Colors

Lime marks the pulse, primary action and granted permissions. Sky blue marks links and keyboard focus. Coral calls attention to errors and destructive controls. Use pale ink for names and values, muted slate for context and charcoal for inputs.

**The branch color rule.** Cycle through lime, mint and periwinkle in directory order. Match each used key’s icon to its branch. Give unused keys a muted icon, a dashed line and a hollow endpoint.

## Typography

Use the system sans serif for instructions and headings. Keep headings medium weight with tight tracking. The used-key count has the lightest weight (250) and largest size (68–92px). Set the three supporting counts in tabular numerals (32px). Use monospace for code and copyable values.

## Layout

Center the header and content within 1060px. On wide screens the signal takes 46% and the directory 47%. Profile uses equal columns for optional details and agent access, in that order. Limit single-column forms to 580px.

At 850px and below, stack the columns with 20px side margins and a 560px content limit. Move navigation from the header to the bottom, clear of the device safe area. At 420px and below, reduce key icons to 37px and section headings to 24px.

## Elevation & Depth

Separate flat rows with fine rules. Fading contours give the signal depth. Navigation alone uses a shadow, with a translucent backdrop on small screens.

## Shapes

Use pill buttons, rounded rectangular fields and circular icon backgrounds. Keep row edges straight. Draw icons with rounded stroke ends and joins.

## Components

- **Actions.** Use lime for the next setup step and slate for Copy or Test connection. Keep buttons at least 44px tall. A press scales them to 98%. Keyboard focus uses a blue 2px outline with a 4px offset.
- **Fields.** Put a visible label above each field. Pair read-only values with Copy. Increase copyable text to 16px on narrow screens.
- **Navigation.** Pair icons with Overview, Agents, Profile and Health. Highlight the current page. Place labels beneath icons on mobile.
- **Agent rows.** On Overview and Agents, show the last request time or “No requests yet”. Expand in place to show the key ID, Manage access, setup instructions and a confirmation checkbox before revocation.
- **Permissions.** On Profile, summarize access beneath each agent name. Reuse the same checkbox groups when creating a key. Group personal context and health access separately. Show categories only when daily readings or baseline comparisons are selected. One Save changes button saves the profile and all sharing choices.

## Do's and Don'ts

- **Do** pair a solid branch and filled endpoint with a recorded request.
- **Do** show a prompt to add an agent when the directory is empty.
- **Don't** infer a live connection from past key use. Show the Google Health check separately.
- **Don't** repeat an API key after the one-time setup screen.
