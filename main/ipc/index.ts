/** Every IPC handler the app registers, in one call. */
import { registerStoreIpc } from './store'
import { registerPhotoIpc } from './photo'
import { registerSystemIpc } from './system'
import { registerSettingsIpc, registerSettingsFileIpc } from './settings'
import { registerLimitsIpc } from './limits'
import { registerMediaIpc } from './media'
import { registerFilesIpc } from './files'
import { registerPrivacyIpc } from './privacy'
import { registerAppsIpc } from './apps'
import { registerUsageIpc } from './usage'
import { registerBatteryIpc } from './battery'
import { registerDisplayIpc } from './display'
import { registerScreenTimeIpc } from './screentime'
import { registerWeatherIpc } from './weather'
import { registerAgentsIpc } from './agents'
import { registerRunnerIpc } from './runner'
import { registerDevtoolsIpc } from './devtools'
import { registerNetworkIpc } from './network'
import { registerVolumeIpc } from './volume'
import { registerClipboardIpc } from './clipboard'
import { registerActivityIpc } from './activity'
import { registerLyricsIpc } from './lyrics'
import { registerLicenseIpc } from './license'
import { registerGitHubIpc } from './github'
import { registerFlowIpc } from './flow'
import { registerPhoneIpc } from './phone'
import { registerFeedsIpc } from './feeds'
import { registerNotificationsIpc } from './notifications'

export function registerIpc() {
  registerStoreIpc()
  registerPhotoIpc()
  registerSystemIpc()
  registerSettingsIpc()
  registerSettingsFileIpc()
  registerLimitsIpc()
  registerMediaIpc()
  registerFilesIpc()
  registerPrivacyIpc()
  registerAppsIpc()
  registerUsageIpc()
  registerBatteryIpc()
  registerDisplayIpc()
  registerScreenTimeIpc()
  registerWeatherIpc()
  registerAgentsIpc()
  registerRunnerIpc()
  registerDevtoolsIpc()
  registerNetworkIpc()
  registerVolumeIpc()
  registerClipboardIpc()
  registerActivityIpc()
  registerLyricsIpc()
  registerLicenseIpc()
  registerGitHubIpc()
  registerFlowIpc()
  registerPhoneIpc()
  registerFeedsIpc()
  registerNotificationsIpc()
}

