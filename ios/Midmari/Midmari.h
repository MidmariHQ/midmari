#include <stdint.h>

/// The start of the app, in crates/app/src/lib.rs.
void midmari_main(void);

/// A button of the lasting notification, in crates/adapters/src/platform/ios.rs.
void midmari_press(int32_t what);

/// The place of the file that a person picked, or null. In crates/adapters/src/platform/picker_ios.rs.
void midmari_picked(const char *path);

/// Adds a line to the log of the app.
void midmari_note(const char *text);
