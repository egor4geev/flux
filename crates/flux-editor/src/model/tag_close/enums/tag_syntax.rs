/// How a language's tree-sitter grammar represents tags for auto-closing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagSyntax {
    /// HTML and HTML-based component templates (`html`, `vue`, `svelte`, `astro`, `angular`).
    /// HTML void elements (`<br>`, `<img>`, `<input>`, …) are not closed; tag matching is ASCII
    /// case-insensitive.
    Html,
    /// JavaScript / TypeScript with JSX (`javascript`, `jsx`, `tsx`).
    /// Lowercase HTML void elements are not closed, while PascalCase components (`<Link>`,
    /// `<Input>`) are closed; tag matching is case-sensitive and allows member names (`Foo.Bar`).
    Jsx,
}
