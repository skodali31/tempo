import { useId } from "react";

// Each piece has a continuous silhouette and a separate set of polished faces.
const cuts: Record<string, [string, string, string]> = {
  P: ["M21 27a10 10 0 1 1 6 0Q27 35 37 43L39 51H9L11 43Q21 35 21 27Z",
    "M21 27L13 43H23L24 28M17 18L22 11L27 12Z", "M25 28L33 43H24ZM17 23L31 18L25 27Z"],
  R: ["M6 6H14V13H20V6H28V13H34V6H42V18L37 23L35 39L40 44V51H8V44L13 39L11 23L6 18Z",
    "M8 18H39L35 21H12ZM13 23H21L17 39H15ZM15 40H34L11 44Z","M24 23H36L34 39H29ZM30 7H33V15H30Z"],
  N: ["M8 51L10 43L26 28L22 24L11 31L5 27L7 20L20 8L19 3Q39 10 39 29L36 42L40 46V51Z",
    "M7 21L20 10L29 13L18 14ZM22 6Q40 17 36 37L32 18ZM11 43L28 26L23 42Z",
    "M26 15L31 22L25 39L34 42L35 30ZM8 26L21 20L12 29ZM18 16L22 15L19 19Z"],
  B: ["M22 10a4 4 0 1 1 4 0L29 13L21 26L32 16Q43 27 30 34L31 39L40 45V51H8V45L17 39L18 34Q4 25 22 10Z",
    "M23 11L14 23L20 29L20 22L27 13ZM17 40L27 40L10 45Z","M23 30L33 19L30 32L16 32ZM24 35H30V39Z"],
  Q: ["M12 37L6 16a4 4 0 1 1 3-1L17 24L15 11a4 4 0 1 1 3-1L24 22L30 10a4 4 0 1 1 3 1L31 24L39 15a4 4 0 1 1 3 1L36 37L35 41L41 45V51H7V45L13 41Z",
    "M8 17L17 26L20 36L14 35ZM18 14L24 24L21 34ZM14 41H28L9 45Z","M24 23L30 14L27 35H23ZM31 26L40 17L32 36Z"],
  K: ["M21 15V11H16V6H21V1H27V6H32V11H27V15Q48 8 43 26L35 38V41L41 45V51H7V45L13 41V38L5 26Q0 8 21 15Z",
    "M6 20L16 15L22 18L15 29ZM14 41H29L9 45ZM22 2H24V14H22Z","M24 18L35 15L41 22L24 36ZM7 24L20 35L14 35Z"],
};

export function Facet({ symbol, side }: { symbol: string; side: "white" | "black" }) {
  const id = useId();
  const [outline, shine, shade] = cuts[symbol.toUpperCase()];
  const colors = side === "white"
    ? ["#d6ccc2", "#fffef9", "#ede8e3", "#aea49d", "#eee7de"]
    : ["#292929", "#696868", "#171719", "#09090b", "#414144"];
  return <svg viewBox="0 0 48 56" aria-hidden="true">
    <defs>
      <linearGradient id={id} x1="0" y1="0" x2="1" y2=".25">
        {colors.map((color, i) => <stop key={i} offset={[0,.21,.48,.78,1][i]} stopColor={color} />)}
      </linearGradient>
    </defs>
    <path className="carved" d={outline} fill={`url(#${id})`} />
    <path fill="white" opacity=".42" d={shine}/>
    <path fill="black" opacity=".34" d={shade}/>
    <path d="M10 46H38M10 50H38" stroke="white" opacity=".46"/>
    <path d="M10 49H38" stroke="black" opacity=".38" strokeWidth="2"/>
  </svg>;
}
