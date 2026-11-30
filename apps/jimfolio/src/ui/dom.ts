export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text !== undefined) element.textContent = text;
  return element;
}

export function button(
  className: string,
  label: string,
  onClick?: (event: MouseEvent) => void,
): HTMLButtonElement {
  const element = el("button", className);
  element.type = "button";
  element.textContent = label;
  if (onClick) element.addEventListener("click", onClick);
  return element;
}

export function externalLink(url: string, label: string, className: string): HTMLAnchorElement {
  const link = el("a", className, label);
  link.href = url;
  link.target = "_blank";
  link.rel = "noopener noreferrer";
  return link;
}
