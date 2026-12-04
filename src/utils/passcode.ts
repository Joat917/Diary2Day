// 应用锁口令只允许 ASCII 数字；粘贴、输入法或硬件键盘都会先经过这里。
export function sanitizePasscode(value: string): string {
  return value.replace(/[^0-9]/g, "");
}
