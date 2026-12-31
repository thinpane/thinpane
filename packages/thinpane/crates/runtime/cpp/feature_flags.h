#pragma once

namespace thinpane {

// Has to be called before anything of React Native is used. The flags belong to the
// process and can be set only once, so it does nothing after that.
void setFeatureFlags();

} // namespace thinpane
