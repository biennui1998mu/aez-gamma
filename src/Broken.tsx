import { Component, type ReactNode } from "react";
import { asProblem, type Api } from "./api";
import { t } from "./lang";

/** What is left when the window itself fails: the reason, and the way to a mended version. */
export class Broken extends Component<{ api: Api; children: ReactNode }, { error: unknown; text: string }> {
  override state = { error: null as unknown, text: "" };
  static getDerivedStateFromError(error: unknown) {
    return { error };
  }
  private update = async () => {
    const { api } = this.props;
    this.setState({ text: t`Đang tìm bản mới` });
    try {
      const offer = await api.checkApp();
      if (!offer) return this.setState({ text: t`Chưa có bản mới hơn. Hãy chụp màn hình này gửi người làm app.` });
      this.setState({ text: t`Đang tải bản ${offer.version}. App tự đóng, cài rồi mở lại.` });
      await api.updateApp(true);
    } catch (error) {
      this.setState({ text: asProblem(error).message });
    }
  };
  override render() {
    if (!this.state.error) return this.props.children;
    return (
      <div className="app">
        <div className="stranded">
          <p>{t`App gặp lỗi khi vẽ màn hình. Mod và save của bạn không bị ảnh hưởng.`}</p>
          <details><summary>{t`Chi tiết`}</summary>{String(this.state.error)}</details>
          <div className="buttons">
            <button onClick={() => location.reload()}>{t`Thử lại`}</button>
            <button className="main" onClick={() => void this.update()}>{t`Cập nhật app`}</button>
          </div>
          {this.state.text && <p role="status">{this.state.text}</p>}
        </div>
      </div>
    );
  }
}
