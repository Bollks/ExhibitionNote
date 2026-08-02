import { useEffect, useState } from "react";
import { Link, useLocation } from "react-router";
import type {
  ArchiveFilter,
  Exhibition,
  ExhibitionCursor,
} from "../../../shared/contracts/exhibition";
import { listExhibitions } from "../api/exhibitions";
import { ExhibitionStatusBadge } from "../components/ExhibitionStatusBadge";

export function ExhibitionListPage() {
  const location = useLocation();
  const [items, setItems] = useState<Exhibition[]>([]);
  const [searchDraft, setSearchDraft] = useState("");
  const [search, setSearch] = useState<string | null>(null);
  const [archiveFilter, setArchiveFilter] =
    useState<ArchiveFilter>("unarchived");
  const [cursor, setCursor] = useState<ExhibitionCursor | null>(null);
  const [nextCursor, setNextCursor] = useState<ExhibitionCursor | null>(null);
  const [error, setError] = useState<string>();

  useEffect(() => {
    let active = true;
    void listExhibitions({
      search,
      archiveFilter,
      lifecycleStatus: null,
      dateKind: null,
      limit: 20,
      cursor,
    })
      .then((page) => {
        if (!active) return;
        setItems(page.items);
        setNextCursor(page.nextCursor);
        setError(undefined);
      })
      .catch(() => {
        if (active) setError("展览列表加载失败。");
      });
    return () => {
      active = false;
    };
  }, [archiveFilter, cursor, search]);

  const warning = (location.state as { cleanupWarning?: boolean } | null)
    ?.cleanupWarning;
  return (
    <section className="content-panel">
      <div className="page-heading page-heading-row">
        <div>
          <p className="eyebrow">本地记录</p>
          <h1>展览列表</h1>
        </div>
        <Link className="primary-button link-button" to="/exhibitions/new">
          添加展览
        </Link>
      </div>
      {warning ? (
        <p className="warning" role="status">
          记录已删除，但有附件文件未能清理。
        </p>
      ) : null}
      <form
        className="list-toolbar"
        onSubmit={(event) => {
          event.preventDefault();
          setCursor(null);
          setSearch(searchDraft.trim() || null);
        }}
      >
        <label>
          搜索展览
          <input
            aria-label="搜索展览"
            value={searchDraft}
            onChange={(event) => setSearchDraft(event.target.value)}
          />
        </label>
        <label>
          归档筛选
          <select
            aria-label="归档筛选"
            value={archiveFilter}
            onChange={(event) => {
              setCursor(null);
              setArchiveFilter(event.target.value as ArchiveFilter);
            }}
          >
            <option value="unarchived">未归档</option>
            <option value="archived">已归档</option>
            <option value="all">全部</option>
          </select>
        </label>
        <button type="submit">搜索</button>
      </form>
      {error ? <p role="alert">{error}</p> : null}
      {!error && items.length === 0 ? (
        <div className="empty-state">
          <p>还没有符合条件的展览。</p>
          <Link to="/exhibitions/new">添加第一条记录</Link>
        </div>
      ) : null}
      <ul className="exhibition-list">
        {items.map((item) => (
          <li key={item.id}>
            <Link to={`/exhibitions/${item.id}`}>
              <span className="record-title">
                {item.lifecycleStatus === "cancelled" ? "[已取消] " : ""}
                {item.name}
              </span>
              <span>{item.venueName ?? "场馆待补充"}</span>
              <ExhibitionStatusBadge exhibition={item} />
            </Link>
          </li>
        ))}
      </ul>
      {nextCursor ? (
        <button onClick={() => setCursor(nextCursor)} type="button">
          下一页
        </button>
      ) : null}
    </section>
  );
}
