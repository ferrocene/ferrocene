.. SPDX-License-Identifier: MIT OR Apache-2.0
   SPDX-FileCopyrightText: The Ferrocene Developers

.. _aarch64-certified-qnx:

:target:`aarch64-certified-qnx`
====================================

The ``aarch64-certified-qnx`` Ferrocene target provides support for QNX SDP 8.0+ on
ARMv8-A processors operating in AArch64 mode.

.. note::

    QNX SDP 8.0 only supports :ref:`x86_64-unknown-linux-gnu` and
    :ref:`x86_64-pc-windows-msvc` as host platforms.

    Currently, Ferrocene only qualifies cross compilation to this target from
    :ref:`x86_64-unknown-linux-gnu`. Cross-compilation from
    :ref:`x86_64-pc-windows-msvc` is experimental and cross-compilation from
    :ref:`aarch64-apple-darwin` is unsupported.

Prerequisites
-------------

This target requires `QNX Software Development Platform 8.0.5 (QNX SDP 8.0.5)
<https://blackberry.qnx.com/en/products/foundation-software/qnx-software-development-platform>`_
to be installed.

Typically this is done through `QNX Software Center
<https://www.qnx.com/download/group.html?programid=29178>`_.

Ferrocene is qualified using a specific version QNX SDP version. In safety
critical contexts you must ensure that `com.qnx.qnx800.patchset805` (also
known as GA 8.0.5) is installed.

.. code-block::

    QNX_VERSION="8.0.0.00141T202311271501L"
    PATCHSET_VERSION="8.0.5.00390T202606231321L"

    qnx/qnxsoftwarecenter/qnxsoftwarecenter_clt \
        -installBaseline com.qnx.qnx800/$QNX_VERSION \
        -installPackage com.qnx.qnx800.patchset805/$PATCHSET_VERSION \
        -destination $HOME/qnx800 \
        -cleanInstall

In an existing QNX SDP 8.0 install you can check for the presence of the
``.packages/metadata/com.qnx.qnx800.target.microkernel.core/2.6.0.00145T202606051700L``
directory.

Ferrocene documents how our internal QNX toolchains are installed and
configured in :doc:`internal procedures (QNX) <internal-procedures:partners/qnx>`.
Your organizational and licensing needs may differ.

Archives to install
-------------------

The following archives are needed when :doc:`installing <user-manual:rustc/install>` this
target as a cross-compilation target:

* ``rust-std-aarch64-certified-qnx``

Required shell environment
--------------------------

To use the target, the following procedures must be undertaken in the shell
running the build.

You must ensure ``$HOME`` is set to a valid path, then source ``qnxsdp-env.sh``
from your QNX SDP 8.0 installation:

.. code-block::

    source $HOME/qnx800/qnxsdp-env.sh


On :ref:`x86_64-pc-windows-msvc`, there exists a ``qnxsdp-env.bat`` if
required. Ferrocene is internally tested using ``bash.exe`` provided by
`Git for Windows <https://www.git-scm.com/download/win>`_.


Required compiler flags
-----------------------

To use the target, the following additional flags must be provided to
``rustc``:

* ``--target=aarch64-certified-qnx``

.. _aarch64-ferrocene-qnx:

.. NOTE: this is a std target so we redirect to a no-std equivalent for library certification.
