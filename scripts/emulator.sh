#!/usr/bin/env bash
# 一键启停 Android 模拟器（无需 Android Studio）
# 用法: ./scripts/emulator.sh [start|stop|restart|status] [--avd NAME] [--timeout SEC] [-- ARGS...]
set -euo pipefail

AVD_NAME="${NAS_AVD:-Medium_Phone_API_37.0}"
BOOT_TIMEOUT="${NAS_EMULATOR_TIMEOUT:-180}"
EXTRA_ARGS=()
COMMAND="start"

# ---- 参数解析 ----
while [[ $# -gt 0 ]]; do
  case "$1" in
    start|stop|restart|status|clean-locks)
      COMMAND="$1"; shift ;;
    --avd)
      AVD_NAME="${2:?--avd 需要一个名称}"; shift 2 ;;
    --timeout)
      BOOT_TIMEOUT="${2:?--timeout 需要秒数}"; shift 2 ;;
    --)
      shift; EXTRA_ARGS+=("$@"); break ;;
    -h|--help)
      cat <<'EOF'
用法: ./scripts/emulator.sh [命令] [选项]

命令（默认 start）:
  start        启动模拟器并等待开机完成；已有实例时先停止再启动
  stop         停止当前模拟器并清理残留运行锁
  restart      等价于 stop + start
  status       查看加速状态、adb 设备与开机状态
  clean-locks  仅清理无进程对应的残留 AVD 运行锁

选项:
  --avd NAME   指定 AVD 名称（默认 Medium_Phone_API_37.0，可用 NAS_AVD 覆盖）
  --timeout N  等待开机完成的秒数（默认 180，可用 NAS_EMULATOR_TIMEOUT 覆盖）
  -- ARGS...   透传额外参数给 emulator（如 -- -no-window -no-audio）

环境变量:
  ANDROID_HOME / ANDROID_SDK_ROOT   SDK 路径（默认 ~/Android/Sdk）
EOF
      exit 0 ;;
    *)
      echo "未知参数: $1（用 --help 查看用法）" >&2; exit 2 ;;
  esac
done

# ---- 定位 SDK 工具 ----
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
EMULATOR="$SDK/emulator/emulator"
ADB="$SDK/platform-tools/adb"
for tool in "$EMULATOR" "$ADB"; do
  [[ -x "$tool" ]] || { echo "找不到可执行文件: $tool" >&2; exit 1; }
done

RUN_DIR="/run/user/$(id -u)/avd/running"
LOG_FILE="$HOME/.android/avd/$AVD_NAME.emulator.log"
PID_FILE="$HOME/.android/avd/$AVD_NAME.emulator.pid"

# 获取当前 adb 可见的 emulator 序列号（含 device / offline）
emulator_serials() {
  "$ADB" devices 2>/dev/null | awk '$1 ~ /^emulator-/ && $2 ~ /^(device|offline)$/ {print $1}'
}

# 仅清理无 qemu 进程对应的残留锁（先确认 adb 上已无该模拟器）
clean_stale_locks() {
  [[ -d "$RUN_DIR" ]] || return 0
  # 容器可能看不到宿主的 qemu 进程，以 adb 设备为准，避免误删活动锁
  if [[ -n "$(emulator_serials)" ]]; then
    echo "adb 中仍有模拟器运行，跳过锁清理（请先 stop）"
    return 0
  fi
  if pgrep -f 'qemu-system-.*-avd '"$AVD_NAME" >/dev/null 2>&1; then
    echo "检测到 qemu 进程仍在运行，跳过锁清理"
    return 0
  fi
  local ini pid name
  for ini in "$RUN_DIR"/pid_*.ini; do
    [[ -f "$ini" ]] || continue
    name="$(grep -m1 '^avd.name=' "$ini" 2>/dev/null | cut -d= -f2- || true)"
    [[ "$name" == "$AVD_NAME" ]] || continue
    pid="${ini##*/pid_}"; pid="${pid%.ini}"
    echo "清理残留运行锁: $ini"
    rm -f "$ini"
    [[ -d "$RUN_DIR/$pid" ]] && rm -rf "$RUN_DIR/$pid"
  done
}

do_stop() {
  local serials serial
  serials="$(emulator_serials)"
  if [[ -n "$serials" ]]; then
    for serial in $serials; do
      echo "停止模拟器: $serial"
      "$ADB" -s "$serial" emu kill >/dev/null 2>&1 || true
    done
    # 等待 adb 设备消失
    for _ in $(seq 1 20); do
      [[ -z "$(emulator_serials)" ]] && break
      sleep 0.5
    done
  else
    echo "adb 中未发现运行中的模拟器"
  fi
  clean_stale_locks
  rm -f "$PID_FILE"
  echo "已停止"
}

do_status() {
  echo "AVD:     $AVD_NAME"
  echo "SDK:     $SDK"
  echo "加速:"
  "$SDK/emulator/emulator-check" accel 2>&1 | sed 's/^/  /' || true
  echo "设备:"
  "$ADB" devices | sed 's/^/  /'
  local serial
  for serial in $(emulator_serials); do
    echo "  $serial sys.boot_completed=$("$ADB" -s "$serial" shell getprop sys.boot_completed 2>/dev/null || echo '?')"
  done
}

do_start() {
  # 已有实例先停，避免端口冲突与 already running
  if [[ -n "$(emulator_serials)" ]]; then
    do_stop
  fi
  clean_stale_locks

  echo "启动 AVD: $AVD_NAME"
  echo "日志: $LOG_FILE"
  nohup "$EMULATOR" -avd "$AVD_NAME" -no-snapshot -no-boot-anim \
    "${EXTRA_ARGS[@]}" >"$LOG_FILE" 2>&1 &
  echo $! > "$PID_FILE"

  echo "等待设备上线..."
  local waited=0
  while [[ -z "$(emulator_serials)" ]]; do
    if ! kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
      echo "模拟器进程已退出，请查看日志: $LOG_FILE" >&2
      tail -n 20 "$LOG_FILE" >&2
      exit 1
    fi
    if (( waited >= BOOT_TIMEOUT )); then
      echo "等待设备上线超时（${BOOT_TIMEOUT}s），请查看日志: $LOG_FILE" >&2
      exit 1
    fi
    sleep 1; waited=$((waited + 1))
  done

  local serial
  serial="$(emulator_serials | head -1)"
  echo "设备已上线: $serial，等待系统启动完成（最多 ${BOOT_TIMEOUT}s）..."
  waited=0
  while [[ "$("$ADB" -s "$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" != "1" ]]; do
    if (( waited >= BOOT_TIMEOUT )); then
      echo "开机超时（${BOOT_TIMEOUT}s），当前状态：" >&2
      do_status
      exit 1
    fi
    sleep 1; waited=$((waited + 1))
  done

  echo "模拟器已就绪: $serial（耗时 ${waited}s）"
  do_status
}

case "$COMMAND" in
  start)       do_start ;;
  stop)        do_stop ;;
  restart)     do_stop; do_start ;;
  status)      do_status ;;
  clean-locks) clean_stale_locks; echo "锁清理完成" ;;
esac
