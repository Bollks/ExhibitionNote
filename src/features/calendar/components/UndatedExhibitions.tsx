import { Link } from "react-router";

interface UndatedItem {
  id: string;
  name: string;
}

export function UndatedExhibitions({ items }: { items: UndatedItem[] }) {
  return (
    <section className="undated-section" aria-labelledby="undated-title">
      <h2 id="undated-title">日期待补充</h2>
      {items.length === 0 ? (
        <p>没有待补充日期的展览。</p>
      ) : (
        <ul>
          {items.map((item) => (
            <li key={item.id}>
              <Link to={`/exhibitions/${item.id}`}>{item.name}</Link>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
