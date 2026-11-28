# Run by the AppImage before OpenPresenter starts (ADR-0084): GStreamer
# uses only the plugins inside the AppImage, never the system's (they may
# be another version), and keeps its plugin list in the user's cache.
export GST_PLUGIN_SYSTEM_PATH_1_0="$APPDIR/usr/lib/gstreamer-1.0"
export GST_PLUGIN_PATH_1_0=""
export GST_PLUGIN_SCANNER_1_0="$APPDIR/usr/libexec/gstreamer-1.0/gst-plugin-scanner"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/openpresenter"
mkdir -p "$cache"
export GST_REGISTRY_1_0="$cache/gstreamer-registry-$(uname -m).bin"
