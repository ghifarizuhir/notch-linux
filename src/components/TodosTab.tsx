import { useState, type FormEvent } from "react";
import { CheckCircle2, ListTodo, Plus } from "lucide-react";
import { useTodos } from "../hooks/useTodos";
import { TodoRow } from "./TodoRow";

export function TodosTab() {
  const { todos, loading, error, add, toggle, remove, clearDone } = useTodos();
  const [title, setTitle] = useState("");
  const [submitting, setSubmitting] = useState(false);

  const open = todos.filter((todo) => !todo.done);
  const done = todos.filter((todo) => todo.done);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!title.trim() || submitting) return;
    setSubmitting(true);
    try {
      await add(title);
      setTitle("");
    } catch {
      // The hook renders the failure; keep the typed title for a retry.
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="tab-body">
      <form className="todo-add" onSubmit={submit}>
        <input
          className="text-input"
          value={title}
          onChange={(event) => setTitle(event.currentTarget.value)}
          placeholder="Add a to-do…"
          aria-label="New to-do"
        />
        <button
          type="submit"
          className="primary-button"
          aria-label="Add to-do"
          disabled={!title.trim() || submitting}
        >
          <Plus size={15} aria-hidden="true" />
        </button>
      </form>

      {error ? <p className="inline-error">{error}</p> : null}

      <div className="todo-list">
        {loading ? <p className="muted">Loading…</p> : null}
        {!loading && todos.length === 0 ? (
          <div className="empty-state">
            <ListTodo size={22} aria-hidden="true" />
            <p>Nothing on your list.</p>
          </div>
        ) : null}
        {open.map((todo) => (
          <TodoRow key={todo.id} todo={todo} onToggle={toggle} onDelete={remove} />
        ))}
      </div>

      {done.length > 0 ? (
        <details className="done-section">
          <summary>
            <CheckCircle2 size={13} aria-hidden="true" />
            <span>Done ({done.length})</span>
            <button
              type="button"
              className="text-button"
              onClick={(event) => {
                event.preventDefault();
                event.stopPropagation();
                void clearDone();
              }}
            >
              Clear
            </button>
          </summary>
          <div className="todo-list">
            {done.map((todo) => (
              <TodoRow
                key={todo.id}
                todo={todo}
                onToggle={toggle}
                onDelete={remove}
              />
            ))}
          </div>
        </details>
      ) : null}
    </div>
  );
}
