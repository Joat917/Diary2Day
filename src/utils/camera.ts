interface CameraBridge {
  capture(id: string): void;
  captureVideo(id: string): void;
}

interface CameraResult {
  id: string;
  path: string;
  error: string;
}

interface CameraWindow extends Window {
  ddCamera?: CameraBridge;
  ddCameraResult?: (result: CameraResult) => void;
}

function captureWith(method: "capture" | "captureVideo"): Promise<string | null> {
  const target = window as CameraWindow;
  const bridge = target.ddCamera;
  if (!bridge || typeof bridge[method] !== "function") {
    return Promise.reject(new Error("camera_unavailable"));
  }
  return new Promise((resolve, reject) => {
    const id = `camera-${Date.now()}-${Math.random().toString(36).slice(2)}`;
    const cleanup = () => {
      if (target.ddCameraResult === handler) delete target.ddCameraResult;
    };
    const handler = (result: CameraResult) => {
      if (!result || result.id !== id) return;
      cleanup();
      if (result.error) reject(new Error(result.error));
      else resolve(result.path || null);
    };
    target.ddCameraResult = handler;
    try {
      bridge[method](id);
    } catch (err) {
      cleanup();
      reject(err);
    }
  });
}

// 系统相机由 MainActivity 的 Android 桥接启动；取消时返回空路径。
export function capturePhoto(): Promise<string | null> {
  return captureWith("capture");
}

export function captureVideo(): Promise<string | null> {
  return captureWith("captureVideo");
}
