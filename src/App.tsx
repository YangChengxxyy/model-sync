import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";

interface ToolStatus {
  tool: string;
  installed: boolean;
  config_path: string;
  config_exists: boolean;
  auth_path: string | null;
  auth_exists: boolean;
}

function App() {
  const [tools, setTools] = useState<ToolStatus[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    invoke<ToolStatus[]>("detect_tools")
      .then((result) => {
        setTools(result);
        setLoading(false);
      })
      .catch((err) => {
        console.error("detect_tools failed", err);
        setLoading(false);
      });
  }, []);

  return (
    <main className="container">
      <header>
        <h1>model-sync</h1>
        <p className="subtitle">
          在 opencode、pi、oh-my-pi 之间同步供应商与模型配置
        </p>
      </header>

      <section>
        <h2>配置状态</h2>
        {loading ? (
          <p className="muted">检测中…</p>
        ) : (
          <div className="tool-grid">
            {tools.map((t) => (
              <article
                key={t.tool}
                className={`tool-card ${t.installed ? "ok" : "missing"}`}
              >
                <div className="tool-header">
                  <h3>{t.tool}</h3>
                  <span className={`badge ${t.installed ? "ok" : "missing"}`}>
                    {t.installed ? "已安装" : "未检测到"}
                  </span>
                </div>
                <dl>
                  <dt>配置文件</dt>
                  <dd className="path">
                    {t.config_path}
                    {t.config_exists && (
                      <span className="tag">存在</span>
                    )}
                  </dd>
                  {t.auth_path && (
                    <>
                      <dt>认证文件</dt>
                      <dd className="path">
                        {t.auth_path}
                        {t.auth_exists && (
                          <span className="tag">存在</span>
                        )}
                      </dd>
                    </>
                  )}
                </dl>
              </article>
            ))}
          </div>
        )}
      </section>

      <section className="placeholder">
        <p className="muted">
          🚧 同步功能开发中 —— IR 与转换器尚未实现。
        </p>
      </section>
    </main>
  );
}

export default App;
